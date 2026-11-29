import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { Todo } from '../types'
import { sanitizeHtml } from '../lib/sanitizeHtml'

const todos = ref<Todo[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
const saveQueues = new Map<string, Promise<Todo>>()

function replaceTodo(todo: Todo) {
    const index = todos.value.findIndex((item) => item.id === todo.id)
    if (index === -1) {
        todos.value = [...todos.value, todo]
        return
    }

    const updated = [...todos.value]
    updated[index] = todo
    todos.value = updated
}

export function useTodos() {
    const loadTodos = async () => {
        loading.value = true
        error.value = null
        try {
            todos.value = await invoke<Todo[]>('get_todos')
        } catch (e) {
            error.value = e as string
            console.error('Failed to load todos:', e)
        } finally {
            loading.value = false
        }
    }

    const saveTodo = async (todo: Todo): Promise<Todo> => {
        error.value = null
        const normalizedTodo = { ...todo, content: sanitizeHtml(todo.content) }
        const previous = saveQueues.get(normalizedTodo.id) ?? Promise.resolve(normalizedTodo)
        const current = previous
            .catch(() => normalizedTodo)
            .then(async () => {
                const saved = await invoke<Todo>('save_todo', { todo: normalizedTodo })
                replaceTodo(saved)
                return saved
            })

        saveQueues.set(normalizedTodo.id, current)
        try {
            return await current
        } catch (e) {
            error.value = e as string
            console.error('Failed to save todo:', e)
            throw e
        } finally {
            if (saveQueues.get(normalizedTodo.id) === current) {
                saveQueues.delete(normalizedTodo.id)
            }
        }
    }

    const deleteTodo = async (id: string) => {
        error.value = null
        try {
            await invoke('delete_todo', { id })
            todos.value = todos.value.filter((todo) => todo.id !== id)
        } catch (e) {
            error.value = e as string
            console.error('Failed to delete todo:', e)
            throw e
        }
    }

    const toggleTodo = async (todo: Todo) => {
        await saveTodo({ ...todo, completed: !todo.completed })
    }

    const activeTodos = computed(() =>
        todos.value.filter(t => !t.completed).sort((a, b) => {
            if (a.remind_time && b.remind_time) {
                return new Date(a.remind_time).getTime() - new Date(b.remind_time).getTime()
            }
            if (a.remind_time) return -1
            if (b.remind_time) return 1
            return new Date(b.created_at).getTime() - new Date(a.created_at).getTime()
        })
    )

    const completedTodos = computed(() =>
        todos.value.filter(t => t.completed).sort((a, b) =>
            new Date(b.created_at).getTime() - new Date(a.created_at).getTime()
        )
    )

    return {
        todos,
        loading,
        error,
        activeTodos,
        completedTodos,
        loadTodos,
        saveTodo,
        deleteTodo,
        toggleTodo,
    }
}
