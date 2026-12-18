export const DEFAULT_URL = "http://127.0.0.1:20128/v1";
export function parseProvider(raw) {
  if (typeof raw !== "string" || raw.length > 2048) throw new Error("Enter a valid API base URL.");
  const u = new URL(raw);
  const loopback = ["127.0.0.1", "localhost"].includes(u.hostname);
  if (!(u.protocol === "https:" || (u.protocol === "http:" && loopback)) ||
      u.username || u.password || u.search || u.hash || u.hostname.includes(":")) {
    throw new Error("Use HTTPS or HTTP on localhost / 127.0.0.1, without URL credentials, query, or fragment.");
  }
  const href = u.href.replace(/\/+$/, "");
  // Chrome match patterns grant a host, not a port. Requests use the exact base URL.
  return { base: href, endpoint: href + "/chat/completions",
    permission: u.protocol + "//" + u.hostname + "/*", loopback };
}
export function safeUi(s = {}) {
  const oneOf = (x, options, initial) => options.includes(x) ? x : initial;
  return {
    platformMode: oneOf(s.platformMode, ["auto", "manual"], "auto"),
    platformOverride: oneOf(s.platformOverride, ["custom", "netacad", "wayground", "googleform"], "custom"),
    placement: oneOf(s.placement, ["platform-default", "inline", "edge"], "platform-default"),
    edgeSide: oneOf(s.edgeSide, ["left", "right"], "right"),
    edgeWidth: Number.isInteger(s.edgeWidth) && s.edgeWidth >= 180 && s.edgeWidth <= 800 ? s.edgeWidth : 360,
  };
}
