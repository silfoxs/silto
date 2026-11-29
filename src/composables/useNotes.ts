import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { Note } from '../types'
import { sanitizeHtml } from '../lib/sanitizeHtml'

const notes = ref<Note[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
const saveQueues = new Map<string, Promise<Note>>()

function replaceNote(note: Note) {
    const index = notes.value.findIndex((item) => item.id === note.id)
    if (index === -1) {
        notes.value = [...notes.value, note]
        return
    }

    const updated = [...notes.value]
    updated[index] = note
    notes.value = updated
}

export function useNotes() {
    const loadNotes = async () => {
        loading.value = true
        error.value = null
        try {
            notes.value = await invoke<Note[]>('get_notes')
        } catch (e) {
            error.value = e as string
            console.error('Failed to load notes:', e)
        } finally {
            loading.value = false
        }
    }

    const saveNote = async (note: Note): Promise<Note> => {
        error.value = null
        const normalizedNote = { ...note, content: sanitizeHtml(note.content) }
        const previous = saveQueues.get(normalizedNote.id) ?? Promise.resolve(normalizedNote)
        const current = previous
            .catch(() => normalizedNote)
            .then(async () => {
                const saved = await invoke<Note>('save_note', { note: normalizedNote })
                replaceNote(saved)
                return saved
            })

        saveQueues.set(normalizedNote.id, current)
        try {
            return await current
        } catch (e) {
            error.value = e as string
            console.error('Failed to save note:', e)
            throw e
        } finally {
            if (saveQueues.get(normalizedNote.id) === current) {
                saveQueues.delete(normalizedNote.id)
            }
        }
    }

    const deleteNote = async (id: string) => {
        error.value = null
        try {
            await invoke('delete_note', { id })
            notes.value = notes.value.filter((note) => note.id !== id)
        } catch (e) {
            error.value = e as string
            console.error('Failed to delete note:', e)
            throw e
        }
    }

    const sortedNotes = computed(() =>
        [...notes.value].sort((a, b) =>
            new Date(b.updated_at).getTime() - new Date(a.updated_at).getTime()
        )
    )

    return {
        notes,
        loading,
        error,
        sortedNotes,
        loadNotes,
        saveNote,
        deleteNote,
    }
}
