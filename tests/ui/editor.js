// The code editor for Dockerfiles, Compose files, Kubernetes manifests and Terraform: each is coloured as it
// is typed; completions offer what the file's shape allows (keys, values, instructions, blocks) and the words
// it already uses; Enter keeps the indent, Tab indents, Ctrl+S saves.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const sendOf = (type, action) => sent.filter((x) => x.type === type && (action === undefined || x.action === action));
const openFile = (name, text) => {
  hangar.on({ type: "workspace", action: "list", ok: true, files: [{ name }] });
  hangar.on({ type: "workspace", action: "read", ok: true, name, text });
  show("workspace");
  return $("ws-text");
};
const typeAt = (ta, value, caret = value.length) => { ta.value = value; ta.setSelectionRange(caret, caret); ta.dispatchEvent(new Event("input", { bubbles: true })); };
const key = (ta, k, opts = {}) => { const ev = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...opts }); ta.dispatchEvent(ev); return ev; };
const popup = (ta) => ta.closest(".ed").querySelector(".ed-pop");
const labels = (ta) => [...popup(ta).querySelectorAll(".ed-item")].map((x) => x.textContent);
const classed = (ta, cls) => [...ta.closest(".ed").querySelectorAll(`pre .${cls}`)].map((x) => x.textContent);

t("a Dockerfile is coloured: instructions, comments, flags, and an unknown word", () => {
  const ta = openFile("Dockerfile", "FROM alpine AS base\n# a note\nRUN --mount=type=cache apk add curl\nFOO bar\n");
  const box = ta.closest(".ed");
  eq([box.dataset.edLang, classed(ta, "kw"), classed(ta, "c"), classed(ta, "t"), classed(ta, "err")],
    ["dockerfile", ["FROM", "AS", "RUN"], ["# a note"], ["--mount=type=cache"], ["FOO"]], "dockerfile");
});
t("a Compose file: its top-level keys and the keys under them are coloured apart", () => {
  const ta = openFile("compose.yaml", "services:\n  web:\n    image: nginx:alpine\n    privileged: true\n    restart: always\n    ports:\n      - 8080:80\n");
  eq([classed(ta, "top"), classed(ta, "k"), classed(ta, "b"), classed(ta, "n")], [["services"], ["web", "image", "privileged", "restart", "ports"], ["true"], ["8080", "80"]], "compose");
});
t("Terraform is coloured: blocks, attributes, strings and numbers", () => {
  const ta = openFile("main.tf", 'resource "aws_s3_bucket" "b" {\n  bucket = "x"\n  count = 2\n}\n');
  eq([classed(ta, "kw"), classed(ta, "k"), classed(ta, "s"), classed(ta, "n")], [["resource"], ["bucket", "count"], ['"aws_s3_bucket"', '"b"', '"x"'], ["2"]], "tf");
});
t("a Dockerfile: typing FRO offers FROM, and Enter takes it", () => {
  const ta = openFile("Dockerfile", "");
  typeAt(ta, "FRO");
  eq([!popup(ta).hidden, labels(ta)], [true, ["FROM"]], "offered");
  const ev = key(ta, "Enter");
  eq([ta.value, popup(ta).hidden, ev.defaultPrevented], ["FROM ", true, true], "taken");
});
t("a Compose service: typing im offers image, and Enter writes it as a key", () => {
  const ta = openFile("compose.yaml", "services:\n  web:\n    im");
  typeAt(ta, "services:\n  web:\n    im");
  eq(labels(ta).includes("image"), true, "image offered");
  key(ta, "Enter");
  eq(ta.value, "services:\n  web:\n    image: ", "inserted");
});
t("a Compose value: restart offers its policies", () => {
  const ta = openFile("compose.yaml", "services:\n  web:\n    restart: ");
  typeAt(ta, "services:\n  web:\n    restart: ");
  eq(labels(ta), ["no", "always", "on-failure", "unless-stopped"], "policies");
});
t("a Kubernetes manifest: kind offers the kinds, and a container's fields are known under its list", () => {
  const ta = openFile("deploy.yaml", "apiVersion: apps/v1\nkind: Dep");
  typeAt(ta, "apiVersion: apps/v1\nkind: Dep");
  eq(labels(ta), ["Deployment"], "kind");
  const nested = "spec:\n  template:\n    spec:\n      containers:\n        - name: web\n          im";
  const tb = openFile("deploy.yaml", nested);
  typeAt(tb, nested);
  eq(labels(tb).includes("image"), true, "container field");
});
t("Enter keeps the indent, one level deeper after a line that opens a block", () => {
  const ta = openFile("compose.yaml", "services:\n  web:");
  key(ta, "Enter");
  eq(ta.value, "services:\n  web:\n    ", "indent");
});
t("Tab indents the line; Shift+Tab takes it back", () => {
  const ta = openFile("compose.yaml", "a: 1");
  ta.setSelectionRange(0, 0);
  key(ta, "Tab");
  eq(ta.value, "  a: 1", "indented");
  key(ta, "Tab", { shiftKey: true });
  eq(ta.value, "a: 1", "back");
});
t("Terraform: inside a block, typing sou offers source", () => {
  const ta = openFile("main.tf", 'module "net" {\n  sou');
  typeAt(ta, 'module "net" {\n  sou');
  eq(labels(ta), ["source"], "attribute");
});
t("a plain text file offers the words it already uses", () => {
  const ta = openFile("notes.txt", "kubernetes_thing\nkube");
  typeAt(ta, "kubernetes_thing\nkube");
  eq(labels(ta), ["kubernetes_thing"], "words");
});
t("Escape closes the completions without changing the text", () => {
  const ta = openFile("Dockerfile", "FRO");
  typeAt(ta, "FRO");
  key(ta, "Escape");
  eq([popup(ta).hidden, ta.value], [true, "FRO"], "closed");
});
t("Ctrl+S saves the file", () => {
  const ta = openFile("compose.yaml", "name: shop\n");
  sent.length = 0;
  key(ta, "s", { ctrlKey: true });
  eq(sendOf("workspace", "write").map((x) => x.value.name), ["compose.yaml"], "saved");
});
report(R);
