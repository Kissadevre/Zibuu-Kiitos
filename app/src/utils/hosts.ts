import type {Host,Group,Identity,AuthMethod} from '../api'
/** Public-only connection summary with the same inheritance order as Rust. */
export function connectionSummary(host:Host,groups:Group[],identities:Identity[]){
 let port=host.port,username=host.username,identityId=host.identity_id,groupId=host.group_id,groupUsername:string|null=null
 const path:string[]=[],seen=new Set<string>()
 while(groupId&&!seen.has(groupId)){seen.add(groupId);const group=groups.find(g=>g.id===groupId);if(!group)break;path.unshift(group.name);port??=group.default_port;groupUsername??=group.default_username;identityId??=group.default_identity_id;groupId=group.parent_id}
 const identity=identities.find(i=>i.id===identityId)
 let auth:AuthMethod|null=host.auth_method,key=host.key_id,hasPassword=host.has_password
 if(identity&&(!auth||auth==='identity')){username??=identity.username;auth=identity.auth_method;key??=identity.key_id;hasPassword ||= identity.has_password}
 username??=groupUsername
 if(!auth||auth==='identity')auth=key?'key':hasPassword?'password':'agent'
 return {port:port??22,username:username??'root',auth,identity,groupPath:path.join(' / ')}
}
