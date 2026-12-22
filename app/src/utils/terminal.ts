import type { TerminalExit } from "../bindings/TerminalExit";
/** Buffer only while an open request is pending; unrelated exits never affect a pane. */
export function terminalExitBuffer(apply: (event: TerminalExit) => void) {
    let opening = false, sessionId: string | undefined;
    const early = new Map<string, TerminalExit>();
    return {
        begin() { opening = true; sessionId = undefined; early.clear(); },
        receive(event: TerminalExit) {
            if (event.session_id === sessionId)
                apply(event);
            else if (opening)
                early.set(event.session_id, event);
        },
        attach(id: string) {
            sessionId = id;
            opening = false;
            const event = early.get(id);
            early.clear();
            if (event)
                apply(event);
            return !event;
        },
        clear() { opening = false; sessionId = undefined; early.clear(); },
    };
}

/**
 * The WebGL renderer only on Chromium webviews (WebView2 on Windows). In
 * WebKit (WKWebView on macOS, WebKitGTK on Linux) it can paint a black canvas
 * over the terminal, so those keep xterm's DOM renderer.
 */
export function useWebglRenderer(userAgent: string): boolean {
    return /\b(Chrome|Chromium|Edg)\//.test(userAgent);
}
