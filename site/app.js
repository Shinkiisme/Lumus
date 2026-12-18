(() => {
  const top = document.querySelector(".top");
  const motion = matchMedia("(prefers-reduced-motion: no-preference)");
  const revealChange = (element, direction = 0) => {
    if (!motion.matches) return;
    element.animate([
      { opacity: .45, transform: direction ? `translateX(${direction * 18}px)` : "translateY(6px)" },
      { opacity: 1, transform: "none" }
    ], { duration: 260, easing: "cubic-bezier(.2,.8,.2,1)" });
  };
  const apply = document.querySelector(".update button");
  if (apply) {
    const lesson = document.querySelector(".extra");
    const room = document.querySelector(".db");
    const headline = document.querySelector(".update b");
    const info = document.querySelector(".update p");
    const cases = document.querySelector(".cases");
    const hint = document.querySelector(".hint");
    let move = false;
    let accepted = false;
    const showSchedule = () => {
      const moved = move && accepted;
      lesson.hidden = move || !accepted;
      room.classList.toggle("changed", moved);
      const number = moved ? "F104" : "E207";
      room.querySelector("small").textContent = number;
      room.setAttribute("aria-label", "Thứ Hai, 7 giờ 30, Cơ sở dữ liệu, phòng " + number);
      apply.textContent = accepted ? "Hoàn tác" : "Áp dụng";
      headline.textContent = move
        ? (accepted ? "Đã đổi sang phòng F104" : "Cơ sở dữ liệu đổi phòng")
        : (accepted ? "Đã thêm buổi học bù" : "Học bù môn Cơ sở dữ liệu");
      info.textContent = move ? "Thứ Hai, 14/12 · E207 → F104" : "Thứ Ba, 15/12 · 07:30 · F104";
      hint.innerHTML = accepted
        ? "Lịch mẫu đã cập nhật. Bấm <strong>Hoàn tác</strong> để quay lại lịch cũ."
        : move ? "Bấm <strong>Áp dụng</strong> để đổi phòng học thứ Hai từ E207 sang F104."
        : "Bấm <strong>Áp dụng</strong> để thêm buổi học thứ Ba vào lịch mẫu.";
      revealChange(headline.parentElement);
      revealChange(hint);
    };
    cases.hidden = false;
    const options = [...cases.querySelectorAll("button")];
    options.forEach((button, i) => button.addEventListener("click", () => {
      if (move === (i === 1)) return;
      move = i === 1;
      accepted = false;
      options.forEach(option => option.setAttribute("aria-pressed", String(option === button)));
      showSchedule();
    }));
    apply.hidden = false;
    apply.addEventListener("click", () => {
      accepted = !accepted;
      showSchedule();
    });
  }

  const advance = document.querySelector(".advance");
  if (advance) {
    const sample = document.querySelector(".alert-sample");
    advance.hidden = sample.hidden = false;
    const remind = () => {
      const minutes = Number(advance.querySelector(":checked").value);
      const duration = minutes === 60 ? "1 giờ" : minutes + " phút";
      sample.querySelector("time").textContent = "23:" + String(60 - minutes).padStart(2, "0") + " Chủ nhật";
      sample.querySelector("strong").textContent = "Còn " + duration + " để nộp bài";
    };
    remind();
    advance.addEventListener("change", () => {
      remind();
      revealChange(sample);
    });
  }

  const hero = document.querySelector(".hero");
  if (hero) {
    const moment = hero.querySelector(".moment");
    const setEvening = (evening) => {
      document.body.classList.toggle("dusk", evening);
      moment.setAttribute("aria-checked", String(evening));
      document.querySelector('meta[name="theme-color"]').content = evening ? "#061331" : "#b4ddff";
    };
    const hour = new Date().getHours();
    setEvening(hour < 6 || hour >= 18);
    moment.hidden = false;
    moment.addEventListener("click", () => {
      const swap = () => setEvening(!document.body.classList.contains("dusk"));
      if (!motion.matches || !document.startViewTransition) return swap();
      const toggle = moment.querySelector(".sky-switch").getBoundingClientRect();
      document.documentElement.style.setProperty("--origin",
        (toggle.left + toggle.width / 2) + "px " + (toggle.top + toggle.height / 2) + "px");
      document.startViewTransition(swap);
    });

    const flight = hero.querySelector(".flight");
    const journey = document.querySelector(".journey");
    const route = journey.querySelector("path");
    const plane = journey.querySelector("use");
    const title = document.querySelector("#h-tour");
    const calendar = document.querySelector(".planner-top svg");
    let sky, turn, length, landing, size, lastOpacity;
    function updateScroll() {
      const y = Math.max(0, scrollY);
      const opacity = 1 - (1 - Math.min(1, y / 144)) ** 2;
      if (opacity !== lastOpacity) {
        top.style.setProperty("--header-opacity", opacity);
        lastOpacity = opacity;
      }
      if (!landing || !motion.matches) return;
      const flying = y > 0 && y < landing;
      document.body.classList.toggle("flying", flying);
      if (!flying) {
        flight.style.opacity = "";
        return;
      }
      flight.style.opacity = Math.max(0, 1 - y / 140);
      // Give the wide turn and the descent their own share of the scroll.
      const split = sky - Math.min(sky, innerHeight) * .14;
      const distance = y < split ? turn * y / split
        : turn + (length - turn) * (y - split) / (landing - split);
      const p = route.getPointAtLength(distance);
      const next = route.getPointAtLength(distance + 3);
      const heading = Math.atan2(next.y - p.y, next.x - p.x) * 180 / Math.PI;
      const scale = size * (1 - .52 * Math.min(1, distance / turn)) * Math.min(1, (length - distance) / 80);
      journey.classList.toggle("over-paper", p.y > sky);
      journey.style.opacity = Math.min(1, (length - distance) / 100);
      route.setAttribute("stroke-dashoffset", 146 - distance);
      plane.setAttribute("transform", `translate(${p.x} ${p.y}) rotate(${heading + 30}) scale(${scale}) translate(-264 -44)`);
    }
    function plot() {
      if (!motion.matches) {
        updateScroll();
        flight.style.opacity = "";
        document.body.classList.remove("flying");
        return;
      }
      const start = flight.getBoundingClientRect();
      const end = calendar.getBoundingClientRect();
      const w = hero.offsetWidth;
      const x = end.left + end.width / 2;
      const bottom = end.top + scrollY + end.height / 2;
      const heading = title.getBoundingClientRect();
      const gutter = heading.left / 2;
      sky = hero.offsetHeight;
      size = start.width / 330;
      const mid = (sky + heading.top + scrollY) / 2;
      const right = w - Math.max(gutter, w * .04);
      const cx = start.left + 264 * size;
      const cy = start.top + scrollY + 44 * size;
      const reach = Math.min(90, (w - cx) * .6);
      const dive = `M${cx} ${cy} c${reach} ${-reach * .58} ${right - cx} 0 ${right - cx} ${reach}
        C${right} ${mid - 50} ${w * .86} ${mid} ${w * .5} ${mid}
        S${gutter} ${mid + 8} ${gutter} ${mid + 150}`;
      journey.setAttribute("height", bottom + 40);
      route.setAttribute("d", dive);
      turn = route.getTotalLength();
      route.setAttribute("d", dive + `
        C${gutter * 2} ${mid + 420} 0 ${bottom - 360} ${gutter} ${bottom - 100}
        Q${gutter} ${bottom} ${x} ${bottom}`);
      length = route.getTotalLength();
      landing = bottom - Math.min(innerHeight * .43, 400);
      updateScroll();
    }
    const layout = new ResizeObserver(plot);
    [hero, title.parentElement, document.querySelector(".changes")].forEach(el => layout.observe(el));
    motion.addEventListener("change", plot);
    addEventListener("scroll", updateScroll, { passive: true });

    const reveal = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        entry.target.classList.add("in-view");
        reveal.unobserve(entry.target);
      }
    }, { threshold: 0.14 });
    document.querySelectorAll(".topics details[open] .preview, .example, .books, .bag").forEach((el) => reveal.observe(el));
  }

  const menu = document.querySelector(".menu");
  if (menu) {
    const closeMenu = () => menu.setAttribute("aria-expanded", "false");
    menu.addEventListener("click", () => {
      menu.setAttribute("aria-expanded", String(menu.getAttribute("aria-expanded") !== "true"));
    });
    document.addEventListener("click", (event) => {
      if (!menu.contains(event.target)) closeMenu();
    });
    top.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && menu.getAttribute("aria-expanded") === "true") {
        closeMenu();
        menu.focus();
      }
    });
    top.addEventListener("focusout", (event) => {
      if (!top.contains(event.relatedTarget)) closeMenu();
    });
  }

  for (const group of document.querySelectorAll(".choices")) {
    const choices = [...group.querySelectorAll("summary")];
    choices.forEach((choice, i) => {
      choice.addEventListener("click", event => {
        if (choice.parentElement.open) event.preventDefault();
        if (group.classList.contains("topics")) {
          const current = group.querySelector("[open] summary");
          if (current && current !== choice) {
            current.parentElement.querySelector(".preview").classList.remove("in-view");
            revealChange(choice.parentElement.querySelector(".preview"), i > choices.indexOf(current) ? 1 : -1);
          }
          requestAnimationFrame(() => group.scrollIntoView({ block: "start" }));
        }
      });
      choice.addEventListener("keydown", event => {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
        if (!step) return;
        event.preventDefault();
        const next = choices[(i + step + choices.length) % choices.length];
        next.focus();
        next.click();
      });
    });
  }
  const topics = [...document.querySelectorAll(".topics details")];
  const followHash = () => {
    const topic = topics.find((el) => el.id === location.hash.slice(1));
    if (topic) topic.open = true;
  };
  followHash();
  addEventListener("hashchange", followHash);

  const viewer = document.querySelector(".viewer");
  if (viewer?.showModal) {
    const image = viewer.querySelector("img");
    const scale = image.parentElement;
    const desktop = [...document.querySelectorAll(".shot, .remind .zoom")];
    const phones = [...document.querySelectorAll(".phone")];
    let shots = desktop;
    const [previous, next] = viewer.querySelectorAll("nav button");
    const position = viewer.querySelector("output");
    let current = 0;
    const show = (index) => {
      const direction = Math.sign(index - current);
      current = (index + shots.length) % shots.length;
      const shot = shots[current];
      scale.setAttribute("aria-pressed", "false");
      viewer.classList.toggle("portrait", shot.classList.contains("phone"));
      image.src = shot.href;
      image.alt = shot.querySelector("img").alt;
      if (viewer.open) revealChange(image, direction);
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
    [...desktop, ...phones].forEach((link) => {
      link.addEventListener("click", (event) => {
        if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        shots = link.classList.contains("phone") ? phones : desktop;
        show(shots.indexOf(link));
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

  const demo = document.querySelector("#demo");
  if (demo?.showModal) {
    const video = demo.querySelector("video");
    const play = (event) => {
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      demo.showModal();
      video.play().catch(() => video.focus());
    };
    document.querySelectorAll(".watch").forEach((link) => link.addEventListener("click", play));
    demo.addEventListener("click", (event) => {
      if (event.target === demo) demo.close();
    });
    demo.addEventListener("close", () => video.pause());
    if (location.hash === "#demo") demo.showModal();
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
  if (primary) {
    document.querySelectorAll(".instructions").forEach(button => {
      const guide = document.getElementById(button.getAttribute("aria-controls"));
      guide.hidden = true;
      button.hidden = false;
      button.addEventListener("click", () => {
        guide.hidden = !guide.hidden;
        button.setAttribute("aria-expanded", String(!guide.hidden));
      });
    });
    const ua = navigator.userAgent;
    let platform;
    if (/Android/i.test(ua)) platform = "android";
    else if (/Windows NT/i.test(ua)) platform = "windows";
    else if (/Macintosh/i.test(ua) && navigator.maxTouchPoints < 2) platform = "macos";
    else if (/Linux|X11/i.test(ua)) platform = "linux";

    const preferred = document.querySelector(`.also a[href="#os-${platform}"]`);
    if (preferred) {
      primary.href = platform === "windows" ? document.querySelector("#os-windows .button").href : preferred.hash;
      primary.querySelector("span").textContent = "Tải cho " + preferred.textContent;
      preferred.hidden = true;
      preferred.parentElement.prepend("Cũng có trên ");
    }

    const openInstaller = (hash) => {
      const installer = document.getElementById(hash?.slice(1));
      if (installer?.matches(".os details")) installer.open = true;
    };
    openInstaller(location.hash.startsWith("#os-") ? location.hash : preferred?.hash || "#os-windows");
    addEventListener("hashchange", () => openInstaller(location.hash));
    hero.addEventListener("click", (event) => {
      openInstaller(event.target.closest("a")?.hash);
    });
  }
})();
