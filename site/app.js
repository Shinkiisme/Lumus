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
})();
