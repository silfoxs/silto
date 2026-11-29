import { ref, onMounted, onBeforeUnmount } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { Settings, Theme } from '../types'

const settings = ref<Settings>({
    left_click_action: 'todo',
    theme: 'system',
    language: 'zh-CN',
})

let systemThemeMediaQuery: MediaQueryList | null = null
let unlistenSettings: (() => void) | undefined

const handleSystemThemeChange = () => {
    if (settings.value.theme === 'system') {
        void applyTheme('system')
    }
}

function updateSystemThemeListener(theme: Theme) {
    if (typeof window === 'undefined') return

    if (theme === 'system') {
        if (!systemThemeMediaQuery) {
            systemThemeMediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
            systemThemeMediaQuery.addEventListener('change', handleSystemThemeChange)
        }
        return
    }

    systemThemeMediaQuery?.removeEventListener('change', handleSystemThemeChange)
    systemThemeMediaQuery = null
}

async function applyTheme(theme: Theme) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    const tauriWindow = getCurrentWindow()

    updateSystemThemeListener(theme)

    let effectiveTheme: 'light' | 'dark' = 'light'

    if (theme === 'system') {
        effectiveTheme = systemThemeMediaQuery?.matches ? 'dark' : 'light'
    } else {
        effectiveTheme = theme
    }

    if (effectiveTheme === 'dark') {
        document.documentElement.classList.add('dark')
    } else {
        document.documentElement.classList.remove('dark')
    }

    try {
        await tauriWindow.setTheme(effectiveTheme)
        await invoke('apply_vibrancy', { theme: effectiveTheme })
    } catch (e) {
        console.error('Failed to set window theme or vibrancy:', e)
    }
}

export function useSettings() {
    const loadSettings = async () => {
        try {
            const result = await invoke<Settings>('get_settings')
            settings.value = result
            await applyTheme(result.theme)
        } catch (e) {
            console.error('Failed to load settings:', e)
        }
    }

    const saveSettings = async (newSettings: Settings) => {
        try {
            await invoke('save_settings', { settings: newSettings })
            settings.value = newSettings
            await applyTheme(newSettings.theme)
        } catch (e) {
            console.error('Failed to save settings:', e)
            throw e
        }
    }

    const toggleTheme = async () => {
        let newTheme: Theme = 'light'
        if (settings.value.theme === 'light') {
            newTheme = 'dark'
        } else if (settings.value.theme === 'dark') {
            newTheme = 'system'
        } else {
            newTheme = 'light'
        }

        await saveSettings({
            ...settings.value,
            theme: newTheme,
        })
    }

    onMounted(() => {
        void loadSettings()

        void listen<Settings>('settings-changed', async (event) => {
            console.log('Settings changed event received:', event.payload)
            settings.value = event.payload
            await applyTheme(event.payload.theme)
        }).then((stop) => {
            unlistenSettings = stop
        })
    })

    onBeforeUnmount(() => {
        unlistenSettings?.()
        unlistenSettings = undefined
        systemThemeMediaQuery?.removeEventListener('change', handleSystemThemeChange)
        systemThemeMediaQuery = null
    })

    return {
        settings,
        loadSettings,
        saveSettings,
        toggleTheme,
        applyTheme,
    }
}
