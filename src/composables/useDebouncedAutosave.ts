import { onBeforeUnmount } from 'vue'

export function useDebouncedAutosave(
    callback: () => void,
    shouldSkip: () => boolean,
    delay = 500,
) {
    let timeout: ReturnType<typeof setTimeout> | undefined

    const schedule = () => {
        if (shouldSkip()) return
        if (timeout) clearTimeout(timeout)
        timeout = setTimeout(callback, delay)
    }

    onBeforeUnmount(() => {
        if (timeout) clearTimeout(timeout)
    })

    return schedule
}
