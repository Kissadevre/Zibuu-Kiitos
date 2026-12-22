import js from "@eslint/js";
import ts from "typescript-eslint";
import vue from "eslint-plugin-vue";
import vueParser from "vue-eslint-parser";
const noHex = {
  meta: {
    type: "problem",
    schema: [],
    messages: { hex: "Define colors in src/theme/." },
  },
  create(context) {
    return {
      Program() {
        const text = context.sourceCode.text;
        const regex = /#[\da-fA-F]{3}(?:[\da-fA-F]{3})?(?:[\da-fA-F]{2})?\b/g;
        for (const m of text.matchAll(regex))
          context.report({
            loc: context.sourceCode.getLocFromIndex(m.index),
            messageId: "hex",
          });
      },
    };
  },
};
export default ts.config(
  {
    ignores: [
      "dist/**",
      "node_modules/**",
      "src/bindings/**",
      "src/api/**",
      "src-tauri/**",
    ],
  },
  js.configs.recommended,
  ...ts.configs.recommended,
  ...vue.configs["flat/recommended"],
  {
    files: ["**/*.vue"],
    languageOptions: {
      parser: vueParser,
      parserOptions: { parser: ts.parser, extraFileExtensions: [".vue"] },
    },
  },
  {
    files: ["**/*.{ts,vue,js}"],
    languageOptions: {
      globals: {
        window: "readonly",
        document: "readonly",
        navigator: "readonly",
        console: "readonly",
        matchMedia: "readonly",
        ResizeObserver: "readonly",
        MutationObserver: "readonly", getComputedStyle: "readonly",
      requestAnimationFrame:"readonly",cancelAnimationFrame:"readonly",DataTransfer:"readonly",innerWidth:"readonly",TextDecoder:"readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
        setInterval: "readonly",
        clearInterval: "readonly",
        TextEncoder: "readonly",
        URL: "readonly",
        process: "readonly",
        HTMLElement: "readonly",
        HTMLInputElement: "readonly",
        Event: "readonly",
        KeyboardEvent: "readonly",
        MouseEvent: "readonly",
        DragEvent: "readonly",
        ClipboardEvent: "readonly",
        sessionStorage: "readonly",
        crypto: "readonly",
      },
    },
    rules: {
      "vue/no-mutating-props": ["error", { shallowOnly: true }],
      "vue/multi-word-component-names": "off",
      "vue/max-attributes-per-line": "off",
      "vue/singleline-html-element-content-newline": "off",
      "vue/html-indent": "off",
      "vue/html-closing-bracket-newline": "off",
      "vue/first-attribute-linebreak": "off",
      "vue/attributes-order": "off",
      "vue/html-self-closing": "off",
      "vue/attribute-hyphenation": "off",
      "vue/v-on-event-hyphenation": "off",
      "vue/one-component-per-file": "off",
    },
  },
  {
    files: ["src/**/*.css"],
    languageOptions: { parser: ts.parser },
    processor: {
      preprocess(text) {
        return ["export default " + JSON.stringify(text)];
      },
      postprocess(messages) {
        return messages.flat();
      },
    },
  },
  {
    files: ["src/**/*.{ts,vue,css}"],
    ignores: ["src/theme/**"],
    plugins: { tokens: { rules: { "no-hex": noHex } } },
    rules: { "tokens/no-hex": "error" },
  },
);
