import { StreamLanguage } from '@codemirror/language';
import { languageFor } from '../utils/editor';

export async function languageExtension(path: string) {
  switch (languageFor(path)) {
    case 'nginx': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/nginx')).nginx);
    case 'shell': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/shell')).shell);
    case 'properties': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/properties')).properties);
    case 'toml': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/toml')).toml);
    case 'kotlin': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/clike')).kotlin);
    case 'dockerfile': return StreamLanguage.define((await import('@codemirror/legacy-modes/mode/dockerfile')).dockerFile);
    case 'yaml': return (await import('@codemirror/lang-yaml')).yaml();
    case 'json': return (await import('@codemirror/lang-json')).json();
    case 'php': return (await import('@codemirror/lang-php')).php();
    case 'java': return (await import('@codemirror/lang-java')).java();
    case 'sql': return (await import('@codemirror/lang-sql')).sql();
    case 'xml': return (await import('@codemirror/lang-xml')).xml();
    case 'markdown': return (await import('@codemirror/lang-markdown')).markdown();
    default: return [];
  }
}
