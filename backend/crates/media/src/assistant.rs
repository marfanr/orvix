// SPDX-FileCopyrightText: 2026 Mohammad Arfan
//
// SPDX-License-Identifier: AGPL-3.0

use std::{
    error::Error,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use ai::{
    core::{LangCore, RoomContext},
    onnx::Results,
};
use arc_swap::ArcSwapOption;
use axum::extract::ws::Message;
use rtc::rtp_transceiver::rtp_sender::{RTCRtpCodec, RtpCodecKind};
use tokio::{
    sync::mpsc,
    time::{Instant, MissedTickBehavior, interval, timeout, timeout_at},
};
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    peer::PeerCommandInstance,
    sfu::{room::RoomSfu, room_peer::RoomPeer, track::PublishedTrack},
    sync_room_member,
};

pub struct Assistant {
    in_tx: mpsc::Sender<String>,
    room: Arc<RoomSfu>,
    running: Arc<AtomicBool>,
    lang: Arc<LangCore>,
    audio_track: ArcSwapOption<PublishedTrack>,
    conn_id: ArcSwapOption<Uuid>,
    last_mentioned: ArcSwapOption<Instant>,
    pub latest_messages: Arc<ArcSwapOption<Vec<common::ChatMessage>>>,
}

#[derive(Default)]
struct SpeakState {
    seq: u16,
    ts: u32,
    last: Option<Instant>,
}

impl Assistant {
    pub async fn new(room: Arc<RoomSfu>) -> Results<Arc<Self>> {
        let (in_tx, in_rx) = mpsc::channel::<String>(1024);

        let latest_msg = Arc::new(ArcSwapOption::new(None));

        let ctx = RoomContext {
            latest_messages: Arc::clone(&latest_msg),
        };
        let lang = Arc::new(LangCore::new(room.id, ctx).await?);

        let instance = Arc::new(Self {
            in_tx,
            room,
            running: Arc::new(AtomicBool::new(false)),
            lang,
            audio_track: ArcSwapOption::empty(),
            conn_id: ArcSwapOption::empty(),
            last_mentioned: ArcSwapOption::empty(),
            latest_messages: latest_msg,
        });

        instance.spawn(in_rx);
        info!("onstance spawned");
        Ok(instance)
    }

    fn spawn(self: &Arc<Self>, mut rx: mpsc::Receiver<String>) {
        if self
            .running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }

        let room = Arc::clone(&self.room);
        let running = Arc::clone(&self.running);

        let (speak_tx, mut speak_rx) = mpsc::channel::<String>(16);
        let speaker = Arc::clone(self);
        tokio::spawn(async move {
            let mut speak_state = SpeakState::default();

            while let Some(text) = speak_rx.recv().await {
                if let Some(track) = speaker.audio_track.load_full() {
                    _ = try_speak(track, text, &mut speak_state).await;
                }
            }
        });

        let instance = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(e) = instance.join(&room).await {
                warn!("assistant join: {e}");
            }

            const BATCH_WINDOW: Duration = Duration::from_millis(500);
            const LLM_TIMEOUT: Duration = Duration::from_secs(60);

            while let Some(first) = rx.recv().await {
                info!("msg: {first}");
                let mut input = first;

                let deadline = Instant::now() + BATCH_WINDOW;
                while let Ok(Some(msg)) = timeout_at(deadline, rx.recv()).await {
                    info!("msg: {msg}");
                    input.push(' ');
                    input.push_str(&msg);
                }

                let input = input.trim();
                if input.is_empty() || (input.starts_with('[') && input.ends_with(']')) {
                    continue;
                }

                // TODO: only call llm is AI name mentioned
                if Self::is_ai_mentioned(input.to_string()) {
                    instance
                        .last_mentioned
                        .store(Some(Arc::new(Instant::now())));
                    tracing::info!("AI is mentioned");
                }

                // if instance
                //     .last_mentioned
                //     .load_full()
                //     .is_none_or(|last_mentioned| last_mentioned.elapsed().as_secs() > 10)
                // {
                //     continue;
                // }


                match timeout(LLM_TIMEOUT, instance.lang.call(input)).await {
                    Ok(Ok(res)) => {
                        info!("res: {res}");
                        if speak_tx.try_send(res).is_err() {
                            warn!("speak queue unavailable");
                        }
                    }
                    Ok(Err(err)) => warn!("err: {}", err.0),
                    Err(_) => warn!("timeout: {input}"),
                }
            }

            running.store(false, Ordering::Release);
        });
    }

    fn is_ai_mentioned(input: String) -> bool {
        input.to_lowercase().contains(&ai::AI_NAME.to_lowercase())
    }

    pub fn forward_chat(self: &Arc<Self>, msg: common::ChatMessage) {
        self.latest_messages.rcu(|f| {
            let mut next = f.as_deref().map(|v| v.clone()).unwrap_or_default();

            next.push(msg.clone());

            if next.len() > 50 {
                let exc = next.len() - 50;
                next.drain(0..exc);
            }

            Some(Arc::new(next))
        });
    }

    async fn join(&self, room: &Arc<RoomSfu>) -> Result<(), Box<dyn Error + Send + Sync>> {
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let conn_id = Uuid::now_v7();
        self.conn_id.store(Some(Arc::new(conn_id)));

        let dummy_peer = Arc::new(PeerCommandInstance { tx });

        let peer = RoomPeer::new(
            None,
            conn_id,
            Arc::from(format!("{} (Ai)", ai::AI_NAME)),
            dummy_peer,
            None,
            Arc::clone(room),
            true,
        )
        .await
        .map_err(|_| "failed to create AI peer")?;

        room.add_peer(conn_id, peer);

        // TODO: broadcast ws
        let members: Vec<_> = room
            .peers
            .iter()
            .filter_map(|m| Some((m.ws_tx.clone()?, m.key().clone())))
            .collect();

        for (ws, key) in members {
            _ = sync_room_member(&ws, room, &key)
                .await
                .map_err(|e| warn!("sync room member: {e}"));
        }

        let audio_codec = RTCRtpCodec {
            mime_type: "audio/opus".to_owned(),
            clock_rate: 48_000,
            channels: 2,
            ..Default::default()
        };

        let audio_track = room
            .publish_track(
                conn_id,
                RtpCodecKind::Audio,
                audio_codec,
                "q".to_owned(),
                0,
                format!("ai-{conn_id}"),
            )
            .await;

        // room.set_track_active(&audio_track, false).await;
        self.audio_track.store(Some(audio_track));

        Ok(())
    }

    pub async fn disconnect(&self) {
        let Some(conn_id_arc) = self.conn_id.load_full() else {
            return;
        };

        let conn_id: &Uuid = &conn_id_arc;

        self.room.drop_peer(*conn_id).await;

        self.room.broadcast(
            *conn_id,
            Message::text(
                sonic_rs::json !({
                "type": "disconnect", "conn_id": conn_id, "username": format!("{} (Ai)", ai::AI_NAME),
                })
                .to_string(),
            ),
        );
    }

    pub async fn forward(&self, msg: String) {
        _ = self.in_tx.send(msg).await;
    }
}

async fn try_speak(
    track: Arc<PublishedTrack>,
    text: String,
    state: &mut SpeakState,
) -> Results<()> {
    let packets = match tokio::task::spawn_blocking(|| ai::tts::speak(text)).await {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            tracing::warn!("tts failed: {e}");
            return Ok(());
        }
        Err(e) => {
            tracing::warn!("tts task panic: {e}");
            return Ok(());
        }
    };

    if let Some(last) = state.last {
        let gap = (last.elapsed().as_millis() as u64 * 48).saturating_sub(960) as u32;
        state.ts = state.ts.wrapping_add(gap);
    }

    let mut tick = interval(Duration::from_millis(20));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    for (i, encoded) in packets.into_iter().enumerate() {
        tick.tick().await;

        let pkt = rtc::rtp::Packet {
            header: rtc::rtp::header::Header {
                version: 2,
                sequence_number: state.seq,
                timestamp: state.ts,
                marker: i == 0,
                ..Default::default()
            },
            payload: encoded.into(),
        };

        for o in track.outputs.load_full().iter() {
            let _ = o.tx.try_send(pkt.clone());
        }

        state.seq = state.seq.wrapping_add(1);
        state.ts = state.ts.wrapping_add(960);
        state.last = Some(Instant::now());
    }

    Ok(())
}
