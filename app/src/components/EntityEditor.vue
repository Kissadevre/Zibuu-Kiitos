<script setup lang="ts">
import { computed, reactive, ref, onBeforeUnmount } from "vue";
import { useI18n } from "vue-i18n";
import Modal from "./Modal.vue";
import UiButton from "./UiButton.vue";
import FieldGrid, { type Field } from "./FieldGrid.vue";
import { useWorkspace } from "../stores/workspace";
import * as api from "../api";
import type {
  Host,
  Group,
  Identity,
  PortForward,
  HostInput,
  GroupInput,
  IdentityInput,
  PortForwardInput,
  AuthMethod,
  ForwardKind,
} from "../api";
const props = defineProps<{
    kind: "host" | "group" | "identity" | "forward";
    item?: Host | Group | Identity | PortForward;
    hostId?: string;
  }>(),
  emit = defineEmits<{ close: []; remove: [] }>(),
  s = useWorkspace(),
  { t } = useI18n(),
  busy = ref(false),
  error = ref("");
const model = reactive<Record<string, unknown>>({
  name: "",
  address: "",
  port: null,
  username: "",
  auth_method: "ask",
  group_id: s.groupFilter || "",
  identity_id: "",
  key_id: "",
  password: "",
  clear_password: false,
  jump_host_id: "",
  agent_forwarding: false,
  keepalive_secs: 30,
  env_text: "",
  startup_command: "",
  terminal_profile_id: "",
  color: "",
  notes: "",
  favorite: false,
  os_hint: "",
  tags_text: "",
  parent_id: "",
  default_port: null,
  default_username: "",
  default_identity_id: "",
  sort: 0,
  host_id: props.hostId || s.selectedHostId,
  kind: "local",
  bind_address: "127.0.0.1",
  bind_port: 8080,
  target_host: "127.0.0.1",
  target_port: 80,
  auto_start: false,
});
if (props.item) {
  Object.assign(model, props.item);
  if ("env" in props.item)
    model.env_text = Object.entries(props.item.env)
      .map(([k, v]) => `${k}=${v}`)
      .join("\n");
  if ("tags" in props.item) model.tags_text = props.item.tags.join(", ");
}
const title = computed(() =>
  props.kind === "host"
    ? t(props.item ? "hosts.edit" : "hosts.new")
    : props.kind === "group"
      ? t(props.item ? "app.edit" : "hosts.newGroup")
      : props.kind === "identity"
        ? t("modules.identities")
        : t(props.item ? "tunnels.edit" : "tunnels.new"),
);
const none = computed(() => ({ value: "", label: t("app.none") })),
  inherit = computed(() => ({ value: "", label: t("hosts.inherit") }));
const options = (items: { id: string; name: string }[]) => [
  none.value,
  ...items.map((x) => ({ value: x.id, label: x.name })),
];
const auth = () =>
  ["password", "key", "agent", "identity", "ask"].map((value) => ({
    value,
    label: t(`hosts.${value}Method`),
  }));
const fields = computed<Field[]>(() => {
  const common: Field[] = [
    { key: "name", label: "app.name", required: true },
    {
      key: "username",
      label: "hosts.username",
      required: props.kind === "identity",
    },
    {
      key: "auth_method",
      label: "hosts.auth",
      kind: "select",
      options:
        props.kind === "identity"
          ? auth().filter((a) => a.value !== "identity")
          : [inherit.value, ...auth()],
    },
    {
      key: "key_id",
      label: "hosts.key",
      kind: "select",
      options: options(s.keys),
    },
    {
      key: "password",
      label: "hosts.password",
      kind: "password",
      hint:
        props.item && "has_password" in props.item && props.item.has_password
          ? "hosts.savedPassword"
          : undefined,
    },
    { key: "clear_password", label: "hosts.clearPassword", kind: "checkbox" },
  ];
  if (props.kind === "identity") return common;
  if (props.kind === "group")
    return [
      { key: "name", label: "app.name", required: true },
      {
        key: "parent_id",
        label: "hosts.parent",
        kind: "select",
        options: options(
          s.groups.filter((g) => {
            let parent: Group | undefined = g;
            const seen = new Set<string>();
            while (parent) {
              if (parent.id === props.item?.id || seen.has(parent.id))
                return false;
              seen.add(parent.id);
              parent = s.groups.find((x) => x.id === parent?.parent_id);
            }
            return true;
          }),
        ),
      },
      {
        key: "default_port",
        label: "hosts.defaultPort",
        kind: "number",
        min: 1,
        max: 65535,
      },
      { key: "default_username", label: "hosts.defaultUsername" },
      {
        key: "default_identity_id",
        label: "hosts.defaultIdentity",
        kind: "select",
        options: options(s.identities),
      },
      {
        key: "color",
        label: "hosts.color",
        kind: "select",
        options: colorOptions.value,
      },
    ];
  if (props.kind === "forward")
    return [
      {
        key: "host_id",
        label: "tunnels.host",
        kind: "select",
        required: true,
        options: options(s.hosts),
      },
      {
        key: "kind",
        label: "tunnels.kind",
        kind: "select",
        options: ["local", "remote", "dynamic"].map((value) => ({
          value,
          label: t(`tunnels.${value}`),
        })),
      },
      { key: "bind_address", label: "tunnels.bindAddress", required: true },
      {
        key: "bind_port",
        label: "tunnels.bindPort",
        kind: "number",
        required: true,
        min: 1,
        max: 65535,
      },
      ...(model.kind === "dynamic"
        ? []
        : [
            { key: "target_host", label: "tunnels.targetHost", required: true },
            {
              key: "target_port",
              label: "tunnels.targetPort",
              kind: "number" as const,
              required: true,
              min: 1,
              max: 65535,
            },
          ]),
      { key: "auto_start", label: "tunnels.autoStart", kind: "checkbox" },
    ];
  return [
    common[0]!,
    { key: "address", label: "hosts.address", required: true },
    { key: "port", label: "hosts.port", kind: "number", min: 1, max: 65535 },
    common[1]!,
    {
      key: "group_id",
      label: "hosts.group",
      kind: "select",
      options: options(s.groups),
    },
    common[2]!,
    ...(model.auth_method === "identity"
      ? [
          {
            key: "identity_id",
            label: "hosts.identity",
            kind: "select" as const,
            required: true,
            options: options(s.identities),
          },
        ]
      : []),
    ...(model.auth_method === "key" ? [{ ...common[3]!, required: true }] : []),
    ...(model.auth_method === "password" ? [common[4]!, common[5]!] : props.item && 'has_password' in props.item && props.item.has_password ? [{...common[5]!,hint:'hosts.savedPassword'}] : []),
    { key: "tags_text", label: "hosts.tags", hint: "hosts.tagsHint" },
    { key: "os_hint", label: "hosts.os" },
    {
      key: "color",
      label: "hosts.color",
      kind: "select",
      options: colorOptions.value,
    },
    { key: "favorite", label: "hosts.favorite", kind: "checkbox" },
  ];
});
import { colors } from "../theme/tokens";
const colorOptions = computed(() => [
  none.value,
  { value: colors.primary[400], label: t("hosts.blue") },
  { value: colors.secondary, label: t("hosts.pink") },
  { value: colors.accent, label: t("hosts.violet") },
]);
const advanced = computed<Field[]>(() => [
  {
    key: "jump_host_id",
    label: "hosts.jump",
    kind: "select",
    options: options(s.hosts.filter((h) => h.id !== props.item?.id)),
  },
  { key: "keepalive_secs", label: "hosts.keepalive", kind: "number", min: 0 },
  { key: "agent_forwarding", label: "hosts.agentForwarding", kind: "checkbox" },
  { key: "startup_command", label: "hosts.startup", wide: true },
  { key: "terminal_profile_id", label: "hosts.profile" },
  {
    key: "env_text",
    label: "hosts.env",
    kind: "textarea",
    hint: "hosts.envHint",
    wide: true,
  },
  { key: "notes", label: "hosts.notes", kind: "textarea", wide: true },
]);
const str = (k: string) => String(model[k] || ""),
  nullable = (k: string) => str(k) || null,
  num = (k: string) =>
    model[k] === null || model[k] === "" ? null : Number(model[k]),
  bool = (k: string) => !!model[k];
async function save() {
  busy.value = true;
  error.value = "";
  try {
    let env: Record<string, string> = {};
    if (props.kind === "host") {
      for (const line of str("env_text").split("\n").filter(Boolean)) {
        const index = line.indexOf("=");
        if (index < 1 || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(line.slice(0, index)))
          throw new Error(t("hosts.envHint"));
        env[line.slice(0, index)] = line.slice(index + 1);
      }
    }
    const id = props.item?.id || null;
    if (props.kind === "host") {
      const input: HostInput = {
        name: str("name").trim(),
        address: str("address").trim(),
        port: num("port"),
        username: nullable("username"),
        group_id: nullable("group_id"),
        auth_method: nullable("auth_method") as AuthMethod | null,
        identity_id: nullable("identity_id"),
        key_id: nullable("key_id"),
        password: nullable("password"),
        clear_password: bool("clear_password"),
        jump_host_id: nullable("jump_host_id"),
        agent_forwarding: bool("agent_forwarding"),
        keepalive_secs: num("keepalive_secs"),
        env,
        startup_command: nullable("startup_command"),
        terminal_profile_id: nullable("terminal_profile_id"),
        color: nullable("color"),
        notes: str("notes"),
        favorite: bool("favorite"),
        os_hint: nullable("os_hint"),
        tags: [
          ...new Set(
            str("tags_text")
              .split(",")
              .map((x) => x.trim())
              .filter(Boolean),
          ),
        ],
      };
      await api.hosts.save(id, input);
      input.password = null;
    }
    if (props.kind === "group") {
      const input: GroupInput = {
        name: str("name").trim(),
        parent_id: nullable("parent_id"),
        color: nullable("color"),
        sort: num("sort"),
        default_port: num("default_port"),
        default_username: nullable("default_username"),
        default_identity_id: nullable("default_identity_id"),
      };
      await api.groups.save(id, input);
    }
    if (props.kind === "identity") {
      const input: IdentityInput = {
        name: str("name").trim(),
        username: str("username").trim(),
        auth_method: nullable("auth_method") as AuthMethod | null,
        key_id: nullable("key_id"),
        password: nullable("password"),
        clear_password: bool("clear_password"),
      };
      await api.identities.save(id, input);
      input.password = null;
    }
    if (props.kind === "forward") {
      const address = str("bind_address");
      if (
        address !== "127.0.0.1" &&
        address !== "::1" &&
        address !== "localhost" &&
        !window.confirm(t("tunnels.bindWarning", { address }))
      )
        return;
      const input: PortForwardInput = {
        host_id: str("host_id"),
        kind: str("kind") as ForwardKind,
        bind_address: address,
        bind_port: num("bind_port") || 0,
        target_host: str("kind") === "dynamic" ? null : nullable("target_host"),
        target_port: str("kind") === "dynamic" ? null : num("target_port"),
        auto_start: bool("auto_start"),
      };
      await api.forwards.save(id, input);
    }
    model.password = "";
    await s.refresh();
    s.notify(t("app.saved"));
    emit("close");
  } catch (e) {
    if (e instanceof Error) error.value = t("app.error");
    else s.error(e);
  } finally {
    model.password = "";
    busy.value = false;
  }
}
onBeforeUnmount(() => {
  model.password = "";
  model.env_text = "";
});
</script>
<template>
  <Modal :title="title" :wide="kind === 'host'" @close="emit('close')"
    >
<form id="entity-form" @submit.prevent="save">
      <FieldGrid :fields="fields" :model="model" />
      <details v-if="kind === 'host'" class="advanced">
        <summary>{{ t("hosts.advanced") }}</summary>
        <FieldGrid :fields="advanced" :model="model" />
      </details>
      <p v-if="error" role="alert" class="danger-text">{{ error }}</p>
    </form>
    <template #footer
      >
<UiButton v-if="item && kind==='group'" danger :label="t('app.delete')" @click="emit('remove')" /><UiButton :label="t('app.cancel')" @click="emit('close')" /><UiButton
        :label="t(props.item ? 'app.save' : 'app.create')"
        primary
        type="submit"
        form="entity-form"
        :loading="busy" />
</template
  >
</Modal>
</template>
