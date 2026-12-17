(() => {
  const top = document.querySelector(".top");
  const apply = document.querySelector(".update button");
  if (apply) {
    const lesson = document.querySelector(".extra");
    const headline = document.querySelector(".update b");
    apply.hidden = false;
    apply.addEventListener("click", () => {
      lesson.hidden = !lesson.hidden;
      apply.textContent = lesson.hidden ? "Áp dụng" : "Hoàn tác";
      headline.textContent = lesson.hidden ? "Học bù môn Cơ sở dữ liệu" : "Đã thêm buổi học bù";
    });
  }

  const topics = document.querySelectorAll(".topics details");
  const zoom = document.querySelector(".features .zoom");
  const select = (topic) => {
    const shot = topic.querySelector(".shot");
    zoom.href = shot.href;
    zoom.querySelector("img").src = shot.href;
    zoom.querySelector("img").alt = shot.querySelector("img").alt;
  };
  const followHash = () => {
    const topic = [...topics].find((el) => el.id === location.hash.slice(1));
    if (topic) {
      topic.open = true;
      select(topic);
    }
  };
  topics.forEach((topic) => {
    topic.addEventListener("toggle", () => {
      if (!topic.open) return;
      select(topic);
      if (topic.contains(document.activeElement) && topic.getBoundingClientRect().top < top.offsetHeight) {
        topic.scrollIntoView({ behavior: "instant" });
      }
    });
  });
  followHash();
  addEventListener("hashchange", followHash);

  const viewer = document.querySelector(".viewer");
  if (viewer?.showModal) {
    viewer.addEventListener("close", () => {
      if (document.activeElement.matches(".zoom, .shot")) document.activeElement.blur();
    });
    const image = viewer.querySelector("img");
    const scale = image.parentElement;
    const shots = [...document.querySelectorAll(".shot, .remind .zoom")];
    const [previous, next] = viewer.querySelectorAll("nav button");
    const position = viewer.querySelector("output");
    let current = 0;
    const show = (index) => {
      current = (index + shots.length) % shots.length;
      const shot = shots[current];
      scale.setAttribute("aria-pressed", "false");
      image.src = shot.href;
      image.alt = shot.querySelector("img").alt;
      position.value = `${current + 1} / ${shots.length}`;
    };
    previous.addEventListener("click", () => show(current - 1));
    next.addEventListener("click", () => show(current + 1));
    let start;
    viewer.addEventListener("touchstart", (event) => {
      start = event.touches.length === 1 && scale.contains(event.target) &&
        scale.getAttribute("aria-pressed") === "false" ? event.touches[0] : null;
    }, { passive: true });
    viewer.addEventListener("touchcancel", () => { start = null; });
    viewer.addEventListener("touchend", (event) => {
      if (!start) return;
      const end = event.changedTouches[0];
      const dx = end.clientX - start.clientX;
      const dy = end.clientY - start.clientY;
      start = null;
      if (Math.abs(dx) < 48 || Math.abs(dx) < 1.5 * Math.abs(dy)) return;
      if (event.cancelable) event.preventDefault();
      show(current + (dx < 0 ? 1 : -1));
    });
    viewer.addEventListener("keydown", (event) => {
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      show(current + (event.key === "ArrowLeft" ? -1 : 1));
    });
    document.querySelectorAll(".zoom, .shot").forEach((link) => {
      link.addEventListener("click", (event) => {
        if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        show(shots.findIndex((shot) => shot.href === link.href));
        viewer.showModal();
      });
    });
    scale.addEventListener("click", () => {
      scale.setAttribute("aria-pressed", String(scale.getAttribute("aria-pressed") !== "true"));
    });
    viewer.addEventListener("click", (event) => {
      if (event.target === viewer) viewer.close();
    });
  }

  const watch = document.querySelector(".watch");
  watch?.addEventListener("click", () => {
    const video = document.querySelector(".player video");
    video.play().catch(() => video.focus());
  });

  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add("arrived");
          observer.unobserve(entry.target);
        }
      }
    });
    document.querySelectorAll("h2, .window, .pair, .player, .os > div").forEach((el) => observer.observe(el));
  }

  const langs = [...document.querySelectorAll(".lang a")];
  if (langs.length) {
    const tocs = [...document.querySelectorAll("aside ol[lang]")];
    const mark = (id) => {
      langs.forEach((a) => a.setAttribute("aria-current", a.hash === `#${id}` ? "true" : "false"));
      tocs.forEach((o) => (o.hidden = o.lang !== id));
    };
    mark("vi");
    const read = new IntersectionObserver((entries) => {
      entries.forEach((e) => e.isIntersecting && mark(e.target.id));
    }, { rootMargin: "-30% 0px -60% 0px" });
    document.querySelectorAll("article[id]").forEach((a) => read.observe(a));
  }

  document.querySelectorAll("[data-copy]").forEach((b) => {
    b.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(b.previousElementSibling.textContent);
        b.textContent = "Đã chép";
      } catch {
        b.textContent = "Bôi đen để chép";
      }
      setTimeout(() => (b.textContent = "Chép"), 2000);
    });
  });

  const primary = document.querySelector(".hero .button.big");
  const also = document.querySelector(".hero .also");
  if (primary && also) {
    const ua = navigator.userAgent || "";
    let os;
    if (/Android/i.test(ua)) {
      os = {
        href: "#os-android",
        label: "Tải cho Android",
        others: [["#os-windows", "Windows"], ["#os-macos", "macOS"], ["#os-linux", "Linux"]],
      };
    } else if (/Macintosh|Mac OS X/i.test(ua) && !/iPhone|iPad|iPod/i.test(ua) && !(navigator.maxTouchPoints > 1)) {
      os = {
        href: "#os-macos",
        label: "Tải cho macOS",
        others: [["#os-windows", "Windows"], ["#os-linux", "Linux"], ["#os-android", "Android"]],
      };
    } else if (/Linux|X11/i.test(ua)) {
      os = {
        href: "#os-linux",
        label: "Tải cho Linux",
        others: [["#os-windows", "Windows"], ["#os-macos", "macOS"], ["#os-android", "Android"]],
      };
    }
    if (os) {
      const ns = "http://www.w3.org/2000/svg";
      const icon = document.createElementNS(ns, "svg");
      icon.setAttribute("class", "icon");
      icon.setAttribute("aria-hidden", "true");
      const use = document.createElementNS(ns, "use");
      use.setAttribute("href", "#i-download");
      icon.appendChild(use);
      primary.href = os.href;
      primary.replaceChildren(icon, document.createTextNode(os.label));

      const nodes = [document.createTextNode("Miễn phí, mã nguồn mở")];
      os.others.forEach(([href, name]) => {
        const dot = document.createElement("span");
        dot.textContent = "·";
        const link = document.createElement("a");
        link.href = href;
        link.textContent = name;
        nodes.push(document.createTextNode(" "), dot, document.createTextNode(" "), link);
      });
      also.replaceChildren(...nodes);
    }
  }
})();
