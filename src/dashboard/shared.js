function isFa() {
  return document.documentElement.dir === "rtl" || /^fa/i.test(document.documentElement.lang || "");
}

function storageSet(key, value) {
  try {
    if (value == null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

function el(tag, cls, ...kids) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  n.append(...kids);
  return n;
}

function btn(cls, fn, ...kids) {
  const b = el("button", cls, ...kids);
  b.type = "button";
  b.onclick = fn;
  return b;
}

const makeSvgNode = (tag, attrs) => {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs || {})) node.setAttribute(k, String(v));
  return node;
};

function categoryFor(rule) {
  if (rule === "DUP001") return "duplicates";
  if (rule === "CPLX001") return "complexity";
  if (rule === "DEP001" || rule === "DEP002") return "deps";
  return "dead";
}
