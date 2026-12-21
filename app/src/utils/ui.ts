let sequence = 0
/** Local UI identifiers; backend entities use backend-generated IDs. */
export function uiId(){return `ui-${Date.now()}-${++sequence}`}
/** Clipboard API in Tauri; selection fallback for the HTTP mock preview. */
export async function copyText(text:string){
 if(navigator.clipboard){await navigator.clipboard.writeText(text);return}
 const previous=document.activeElement as HTMLElement|null
 const input=document.createElement('textarea');input.value=text;input.style.position='fixed';input.style.opacity='0';input.setAttribute('aria-hidden','true');document.body.append(input);input.select()
 try{if(!document.execCommand('copy'))throw new Error('Clipboard unavailable')}finally{input.remove();previous?.focus()}
}
