(() => {
  const statusEl = document.getElementById("status");
  const clearBtn = document.getElementById("clear");

  const renderSection = (title, items) => {
    const section = document.createElement("div");
    section.className = "status-card";

    const heading = document.createElement("h3");
    heading.textContent = title;
    section.appendChild(heading);

    if (!items || items.length === 0) {
      const empty = document.createElement("p");
      empty.textContent = "No sources configured";
      section.appendChild(empty);
      return section;
    }

    items.forEach((item) => {
      const row = document.createElement("p");
      const pill = document.createElement("span");
      pill.className = `status-pill ${item.connected ? "online" : "offline"}`;
      pill.textContent = item.connected ? "online" : "offline";
      row.appendChild(pill);
      const name = document.createElement("span");
      name.textContent = item.name;
      row.appendChild(name);
      if (item.last_error) {
        const err = document.createElement("span");
        err.textContent = ` - ${item.last_error}`;
        row.appendChild(err);
      }
      section.appendChild(row);
    });

    return section;
  };

  const renderStatus = (status) => {
    statusEl.innerHTML = "";
    const grid = document.createElement("div");
    grid.className = "status-grid";
    grid.appendChild(renderSection("Twitch", status.twitch));
    grid.appendChild(renderSection("YouTube", status.youtube));
    grid.appendChild(renderSection("Mock", status.mock));
    statusEl.appendChild(grid);
  };

  const fetchStatus = async () => {
    try {
      const res = await fetch("/api/status");
      if (!res.ok) return;
      const status = await res.json();
      renderStatus(status);
    } catch (_) {
      // ignore
    }
  };

  if (clearBtn) {
    clearBtn.addEventListener("click", async () => {
      await fetch("/api/clear", { method: "POST" });
    });
  }

  fetchStatus();
  setInterval(fetchStatus, 3000);
})();
