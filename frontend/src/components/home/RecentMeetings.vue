<script setup lang="ts">
import { api } from '@/lib/axios';
import { listRecentMeetings, removeRecentMeeting, type RecentMeeting } from '@/lib/recentMeetings';
import router from '@/router';
import { computed, onMounted, ref } from 'vue';

// recent meeting only saved on local storage after joining some room
// only saved 3 latest joined meeting

const props = defineProps<{
  smallSecondaryBtnCls: string,
  userId: string,
}>()

const relativeTime = (iso: string) => {
  const minutes = Math.round((Date.now() - Date.parse(iso)) / 60_000)
  if (minutes < 1) return 'Just now'
  if (minutes < 60) return `${minutes} min ago`

  const hours = Math.round(minutes / 60)
  if (hours < 24) return `${hours} hr ago`

  const days = Math.round(hours / 24)
  if (days === 1) return 'Yesterday'
  if (days < 7) return `${days} days ago`

  return new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}


const recent = ref<RecentMeeting[]>([])
const recentError = ref('')

const loadRecent = () => {
  recent.value = listRecentMeetings(props.userId)
}

onMounted(() => {
  loadRecent()
});

const sampleRecent = computed<RecentMeeting[]>(() => {
  const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString()
  return [
    {
      alias: 'sample-sprint-planning',
      title: 'Sprint planning',
      lastOpenedAt: ago(90),
      sample: true,
    }
  ]
})

const shownRecent = computed(() => (recent.value.length ? recent.value : sampleRecent.value))
const usingRecentSamples = computed(() => recent.value.length === 0)

const rejoinRecent = async (meeting: RecentMeeting) => {
  recentError.value = ''

  if (meeting.sample) {
    try {
      await api.post('/room', {
        title: meeting.title,
        alias: meeting.alias,
        owner_id: props.userId,
        options: JSON.stringify({ waiting_room: false }),
      })
    } catch (err) {
      const status = (err as { response?: { status?: number } }).response?.status
      if (status !== 409) {
        recentError.value = 'Could not open this meeting. Check your connection and try again.'
        return
      }
    }
  }

  await router.push({ name: 'video-call', params: { id: meeting.alias } })
}

const removeRecent = (meeting: RecentMeeting) => {
  removeRecentMeeting(props.userId, meeting.alias)
  loadRecent()
}
</script>

<template>
	<section class="mt-10 border-t border-stone-300/70 pt-8" aria-labelledby="recent-title">
	            <div class="flex items-baseline justify-between gap-x-3">
	              <h2
	                id="recent-title"
	                class="flex items-center gap-x-2 text-sm font-semibold text-gray-900"
	              >
	                <HistoryIcon class="size-4 text-gray-400" aria-hidden="true" />
	                Recent meetings
	              </h2>
	              <span v-if="usingRecentSamples" class="text-xs text-gray-500">Sample</span>
	            </div>
	            <p class="mt-1 text-xs text-gray-500">
	              {{
	                usingRecentSamples
	                  ? 'Sample history. Rooms you join will replace these.'
	                  : 'Rooms you joined on this device.'
	              }}
	            </p>

	            <ul class="mt-4 divide-y divide-stone-200 border-y border-stone-200">
	              <li
	                v-for="meeting in shownRecent"
	                :key="meeting.alias"
	                class="flex flex-wrap items-center gap-x-3 gap-y-2 py-3"
	              >
	                <span
	                  class="grid size-9 shrink-0 place-items-center rounded-lg bg-stone-100 text-gray-500"
	                  aria-hidden="true"
	                >
	                  <HistoryIcon class="size-4" />
	                </span>
	                <div class="min-w-0 flex-1">
	                  <h3 class="truncate text-sm font-semibold text-gray-900">
	                    {{ meeting.title }}
	                  </h3>
	                  <p class="mt-0.5 text-xs text-gray-500">
	                    {{ relativeTime(meeting.lastOpenedAt) }}
	                  </p>
	                </div>
	                <div class="ml-auto flex shrink-0 items-center gap-x-1">
	                  <button
	                    type="button"
	                    :class="[smallSecondaryBtnCls, 'gap-x-1.5']"
	                    :aria-label="`Rejoin ${meeting.title}`"
	                    @click="rejoinRecent(meeting)"
	                  >
	                    <RotateCcwIcon class="size-3.5" aria-hidden="true" />
	                    Rejoin
	                  </button>
	                  <button
	                    v-if="!meeting.sample"
	                    type="button"
	                    class="inline-flex min-h-9 items-center rounded-md px-2 text-sm font-medium text-gray-500 transition hover:text-danger focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
	                    :aria-label="`Remove ${meeting.title} from history`"
	                    @click="removeRecent(meeting)"
	                  >
	                    Remove
	                  </button>
	                </div>
	              </li>
	            </ul>

	            <p v-if="recentError" role="alert" class="mt-2 text-sm text-danger">
	              {{ recentError }}
	            </p>
	          </section>
</template>
