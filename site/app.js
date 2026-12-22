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

  if (motion.matches && document.querySelector(".example")) {
    const preview = new IntersectionObserver(entries => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        entry.target.classList.add("in-view");
        preview.unobserve(entry.target);
      }
    }, { threshold: .25 });
    document.querySelectorAll(".planner, .update, .alert-sample time, .notification, .film-inline, .os")
      .forEach(el => preview.observe(el));
  }

  const advance = document.querySelector(".advance");
  if (advance) {
    const sample = document.querySelector(".alert-sample");
    const task = document.querySelector(".due select");
    const due = document.querySelector(".due input");
    const days = ["thứ Bảy", "Chủ nhật", "thứ Hai"];
    const two = n => String(n).padStart(2, "0");
    task.closest(".due").hidden = false;
    advance.hidden = false;
    const remind = () => {
      const minutes = Number(advance.querySelector(":checked").value);
      const duration = minutes === 60 ? "1 giờ" : minutes + " phút";
      const selected = task.selectedOptions[0];
      const day = Number(selected.dataset.day);
      const offset = due.valueAsNumber / 60000 - minutes;
      if (!Number.isFinite(offset)) return;
      const clock = (offset + 1440) % 1440;
      const when = days[offset < 0 ? day - 1 : day];
      due.previousElementSibling.textContent = "Hạn nộp " + days[day];
      sample.querySelector("span").textContent = when[0].toUpperCase() + when.slice(1);
      sample.querySelector("time").textContent = two(Math.floor(clock / 60)) + ":" + two(clock % 60);
      sample.querySelector("strong").textContent = "Còn " + duration + " để nộp bài";
      sample.querySelector(".notification span").textContent =
        selected.text + " · Hạn nộp lúc " + due.value + " " + days[day];
    };
    const chooseTask = () => {
      due.value = task.value;
      remind();
    };
    task.addEventListener("change", chooseTask);
    document.querySelectorAll("[data-due]").forEach(link => link.addEventListener("click", event => {
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      task.value = link.dataset.due;
      chooseTask();
    }));
    remind();
    due.addEventListener("input", remind);
    due.addEventListener("blur", () => {
      if (!due.value) due.value = task.value;
      remind();
    });
    advance.addEventListener("change", () => {
      remind();
      revealChange(sample);
    });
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
            revealChange(choice.parentElement.querySelector(".preview"), i > choices.indexOf(current) ? 1 : -1);
          }
          // Wait for the disclosure to open before measuring its visible screenshots.
          requestAnimationFrame(() => {
            const below = [...group.querySelectorAll("[open] .preview img")]
              .some(img => img.getBoundingClientRect().bottom > innerHeight);
            if (below || group.getBoundingClientRect().top < top.offsetHeight - 1) {
              group.scrollIntoView({ block: "start" });
            }
          });
        }
      });
      choice.addEventListener("keydown", event => {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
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
    if (topic) {
      topic.open = true;
      topic.closest(".topics").scrollIntoView({ block: "start" });
    }
  };
  followHash();
  addEventListener("hashchange", followHash);

  const viewer = document.querySelector(".viewer");
  if (viewer?.showModal) {
    const image = viewer.querySelector("img");
    const scale = image.parentElement;
    const frame = scale.parentElement;
    const desktop = [...document.querySelectorAll(".shot, .remind .zoom")];
    const phones = [...document.querySelectorAll(".phone")];
    let shots = desktop;
    const [device, previous, next] = viewer.querySelectorAll("nav button");
    const position = viewer.querySelector("output");
    let current = 0;
    const show = (index) => {
      const direction = Math.sign(index - current);
      current = (index + shots.length) % shots.length;
      const shot = shots[current];
      scale.setAttribute("aria-pressed", "false");
      frame.scrollTo(0, 0);
      viewer.classList.toggle("portrait", shots === phones);
      device.hidden = !shot.closest(".preview");
      device.querySelector("span").textContent = shots === phones ? "Máy tính" : "Android";
      image.src = shot.href;
      image.alt = shot.querySelector("img").alt;
      if (viewer.open) revealChange(image, direction);
      position.value = `${current + 1} / ${shots.length}`;
    };
    device.addEventListener("click", () => {
      const pair = shots[current].closest(".preview");
      shots = shots === phones ? desktop : phones;
      show(shots.findIndex(link => pair.contains(link)));
    });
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
    scale.addEventListener("click", (event) => {
      const zoomIn = scale.getAttribute("aria-pressed") === "false";
      const rect = image.getBoundingClientRect();
      // Keep the chosen part of the screenshot in view. Keyboard activation targets the centre.
      const x = event.detail ? (event.clientX - rect.left) / rect.width : 0.5;
      const y = event.detail ? (event.clientY - rect.top) / rect.height : 0.5;
      scale.setAttribute("aria-pressed", String(zoomIn));
      if (zoomIn) {
        frame.scrollTo(image.clientWidth * x - frame.clientWidth / 2,
          image.clientHeight * y - frame.clientHeight / 2);
      }
    });
    viewer.addEventListener("click", (event) => {
      if (event.target === viewer) viewer.close();
    });
  }

  const demo = document.querySelector("#demo");
  if (demo?.showModal) {
    const inline = document.querySelector(".film-inline");
    const video = inline.querySelector("video");
    const chapterBar = demo.querySelector(".chapters");
    const chapters = [...chapterBar.querySelectorAll("button")];
    const openDemo = () => {
      chapterBar.before(video);
      demo.showModal();
    };
    const play = () => video.play().catch(() => video.focus());
    document.querySelectorAll(".watch, [data-chapter]").forEach(link => link.addEventListener("click", event => {
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      openDemo();
      if (link.dataset.chapter) video.currentTime = Number(link.dataset.chapter);
      else if (video.ended) video.currentTime = 0;
      play();
    }));
    chapters.forEach(button => button.addEventListener("click", () => {
      video.currentTime = Number(button.value);
      play();
    }));
    video.addEventListener("timeupdate", () => {
      if (!demo.open) return;
      const active = chapters.findLast(button => Number(button.value) <= video.currentTime);
      const previous = chapterBar.querySelector("[aria-current]");
      if (previous === active) return;
      previous?.removeAttribute("aria-current");
      active?.setAttribute("aria-current", "true");
    });
    demo.addEventListener("click", (event) => {
      if (event.target === demo) demo.close();
    });
    demo.addEventListener("close", () => {
      video.pause();
      inline.prepend(video);
    });
    if (location.hash === "#demo") openDemo();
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
    else if (/Linux|X11/i.test(ua)) platform = "linux-cmd";

    const preferred = document.querySelector(`.also a[href="#os-${platform}"]`);
    if (preferred) {
      primary.href = platform === "windows" ? document.querySelector("#os-windows .button").href : preferred.hash;
      primary.querySelector("span").textContent = "Tải cho " + preferred.textContent;
      preferred.hidden = true;
      preferred.parentElement.prepend("Cũng có trên ");
    }

    const openInstaller = (hash) => {
      const installer = document.getElementById(hash?.slice(1));
      if (installer?.matches(".os details, #iphone")) installer.open = true;
      // Opening it closes a question above, which moves the page.
      if (installer?.id === "iphone") installer.scrollIntoView();
    };
    openInstaller(location.hash.startsWith("#os-") ? location.hash : preferred?.hash || "#os-windows");
    addEventListener("hashchange", () => openInstaller(location.hash));
    primary.closest(".hero").addEventListener("click", (event) => {
      openInstaller(event.target.closest("a")?.hash);
    });
  }
})();
