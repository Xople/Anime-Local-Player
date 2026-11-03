const TAURI_UNAVAILABLE_MESSAGE =
  'Desktop services are unavailable in this browser preview. Open Local Watch through Tauri to import folders and play local videos.';

export function getErrorMessage(error: unknown, fallback: string): string {
  const message = extractMessage(error);

  if (isTauriUnavailable(message)) {
    return TAURI_UNAVAILABLE_MESSAGE;
  }

  return message || fallback;
}

function extractMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message.trim();
  }

  if (typeof error === 'string') {
    return error.trim();
  }

  if (error && typeof error === 'object' && 'message' in error) {
    return String(error.message).trim();
  }

  return '';
}

function isTauriUnavailable(message: string): boolean {
  const normalized = message.toLowerCase();

  return (
    normalized.includes("cannot read properties of undefined (reading 'invoke')") ||
    normalized.includes('__tauri') ||
    normalized.includes('window is not defined')
  );
}
