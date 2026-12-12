import { getCurrentWebview } from '@tauri-apps/api/webview'

export function setAppZoom(percentage: number): Promise<void> {
	return getCurrentWebview().setZoom(percentage / 100)
}
