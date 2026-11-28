// blog.js — blog listing logic. Loaded only on blog listing pages (/blog/).
// Progressive enhancement: the listing works fully without JavaScript.
// This script only adds an optional client-side filter over post cards.
(() => {
  const slot = document.getElementById("blog-filter-slot");
  const list = document.getElementById("blog-list");
  const status = document.getElementById("blog-filter-status");
  if (!slot || !list) return;

  const posts = Array.from(list.querySelectorAll("article[data-post]"));
  if (posts.length < 2) return; // nothing meaningful to filter yet

  const input = document.createElement("input");
  input.type = "search";
  input.className = "blog-filter";
  input.placeholder = "Filter posts…";
  input.setAttribute("aria-label", "Filter blog posts");
  input.autocomplete = "off";
  slot.appendChild(input);

  let hideTimer = 0;
  const applyFilter = () => {
    const query = input.value.trim().toLowerCase();
    let visible = 0;
    for (const post of posts) {
      const match = !query || post.textContent.toLowerCase().includes(query);
      post.hidden = !match;
      if (match) visible += 1;
    }
    if (status) {
      status.hidden = false;
      status.textContent = query
        ? `${visible} of ${posts.length} posts match “${input.value.trim()}”.`
        : `Showing all ${posts.length} posts.`;
    }
  };

  input.addEventListener("input", () => {
    window.clearTimeout(hideTimer);
    applyFilter();
  });
  input.addEventListener("search", applyFilter);
})();
