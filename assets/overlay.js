(() => {
  const config = window.OVERLAY_CONFIG || {};
  const maxMessages = Number(config.max_messages || 20);
  const ttlSeconds = typeof config.message_ttl_seconds === "number" ? config.message_ttl_seconds : null;
  const showIcons = config.show_platform_icons !== false;
  const theme = config.theme || {};

  const root = document.documentElement;
  if (!showIcons) {
    root.classList.add("no-icons");
  }

  const setVar = (name, value) => {
    if (value === undefined || value === null) return;
    root.style.setProperty(name, value);
  };

  const anchor = (theme.anchor || "left").toString().toLowerCase();
  const anchorClass = ["left", "right", "top", "bottom"].includes(anchor)
    ? `anchor-${anchor}`
    : "anchor-left";
  root.classList.remove("anchor-left", "anchor-right", "anchor-top", "anchor-bottom");
  root.classList.add(anchorClass);

  setVar("--font-family", theme.font_family);
  setVar("--font-size", theme.font_size_px ? `${theme.font_size_px}px` : null);
  setVar("--line-height", theme.line_height);
  setVar("--message-gap", theme.message_gap_px ? `${theme.message_gap_px}px` : null);
  setVar("--username-color", theme.username_color);
  setVar("--message-color", theme.message_color);
  setVar("--shadow-color", theme.shadow_color);
  setVar("--fade-out-ms", theme.fade_out_ms ? `${theme.fade_out_ms}ms` : null);
  setVar("--slide-distance", theme.slide_distance_px ? `${theme.slide_distance_px}px` : null);

  const list = document.getElementById("messages");
  if (!list) return;

  const platformIcon = (platform) => {
    switch ((platform || "").toLowerCase()) {
      case "twitch":
        return "/icons/twitch.svg";
      case "youtube":
        return "/icons/youtube.svg";
      default:
        return null;
    }
  };

  const scheduleRemoval = (row, ttlMs, fadeOutMs) => {
    if (!ttlMs || ttlMs <= 0) return;
    const fadeDelay = Math.max(ttlMs - fadeOutMs, 0);
    if (fadeOutMs > 0) {
      setTimeout(() => row.classList.add("fade-out"), fadeDelay);
    }
    setTimeout(() => row.remove(), ttlMs + 50);
  };

  const trimMessages = () => {
    while (list.children.length > maxMessages) {
      list.removeChild(list.firstChild);
    }
  };

  const renderMessage = (msg) => {
    const row = document.createElement("div");
    row.className = "msg";

    const iconSrc = showIcons ? platformIcon(msg.platform) : null;
    if (iconSrc) {
      const icon = document.createElement("img");
      icon.className = "icon";
      icon.src = iconSrc;
      icon.alt = msg.platform || "";
      row.appendChild(icon);
    }

    const content = document.createElement("div");
    content.className = "content";

    const name = document.createElement("span");
    name.className = "username";
    name.textContent = msg.username ? `${msg.username}:` : "";

    const text = document.createElement("span");
    text.className = "text";
    text.textContent = msg.message || "";

    content.appendChild(name);
    content.appendChild(text);
    row.appendChild(content);
    list.appendChild(row);

    trimMessages();

    if (ttlSeconds) {
      const ttlMs = ttlSeconds * 1000;
      const now = Date.now();
      const timestamp = Number(msg.timestamp_ms || now);
      const remaining = Math.max(ttlMs - (now - timestamp), 0);
      const fadeOutMs = Number(theme.fade_out_ms || 600);
      if (remaining > 0) {
        scheduleRemoval(row, remaining, fadeOutMs);
      } else {
        row.remove();
      }
    }
  };

  const loadSnapshot = async () => {
    try {
      const res = await fetch("/api/messages");
      if (!res.ok) return;
      const messages = await res.json();
      messages.forEach(renderMessage);
    } catch (_) {
      // ignore snapshot failures
    }
  };

  const connectStream = () => {
    const es = new EventSource("/api/stream");
    es.addEventListener("chat", (event) => {
      try {
        const msg = JSON.parse(event.data);
        renderMessage(msg);
      } catch (_) {
        // ignore bad payloads
      }
    });
  };

  loadSnapshot();
  connectStream();
})();
