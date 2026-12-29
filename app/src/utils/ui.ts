import { app } from "../api";
let sequence = 0
/** Local UI identifiers; backend entities use backend-generated IDs. */
export function uiId(){return `ui-${Date.now()}-${++sequence}`}
/** Copies text, also when the click that asked for it is long gone. */
export const copyText = (text: string) => app.copy(text);
