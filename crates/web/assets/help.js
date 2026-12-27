// Bubbles of the "?" buttons.
//
// A button of class "q" carries its text in data-tip. The bubble shows on hover
// and on keyboard focus. A click keeps it open. Escape, a scroll or a click
// elsewhere closes it.
"use strict";

(() =>
{
  const MARGIN = 8;
  const tip = document.createElement("div");
  tip.id = "tip";
  tip.className = "tip";
  tip.setAttribute("role", "tooltip");
  tip.hidden = true;
  addEventListener("DOMContentLoaded", () => document.body.append(tip));

  // Button of the bubble on screen, and whether a click keeps it open.
  let shown = null;
  let pinned = false;

  function hide()
  {
    shown?.removeAttribute("aria-describedby");
    shown = null;
    pinned = false;
    tip.hidden = true;
  }

  function show(button)
  {
    if (shown === button)
    {
      return;
    }
    hide();
    shown = button;
    button.setAttribute("aria-describedby", tip.id);
    tip.textContent = button.dataset.tip;
    tip.hidden = false;
    // The bubble of the ruler goes below the ruler, which it explains.
    const ruler = button.closest(".rule");
    tip.classList.toggle("wide", ruler !== null);
    const { left, top } = button.getBoundingClientRect();
    const bottom = (ruler ?? button).getBoundingClientRect().bottom;
    const highest = innerHeight - tip.offsetHeight - MARGIN;
    const below = bottom + MARGIN;
    const above = top - tip.offsetHeight - MARGIN;
    tip.style.left = `${Math.max(MARGIN, Math.min(left, innerWidth - tip.offsetWidth - MARGIN))}px`;
    tip.style.top = `${below <= highest ? below : Math.max(MARGIN, above)}px`;
  }

  const find = (event) => event.target instanceof Element ? event.target.closest(".q") : null;

  // The button can lie in a label or in a summary, which must not react.
  document.addEventListener("click", (event) =>
  {
    const button = find(event);
    if (!button)
    {
      hide();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (pinned && shown === button)
    {
      hide();
      return;
    }
    show(button);
    pinned = true;
  }, true);
  document.addEventListener("pointerover", (event) =>
  {
    const button = find(event);
    if (!pinned && event.pointerType === "mouse")
    {
      button ? show(button) : hide();
    }
  });
  document.addEventListener("focusin", (event) =>
  {
    const button = find(event);
    if (button?.matches(":focus-visible"))
    {
      show(button);
    }
    else if (!pinned)
    {
      hide();
    }
  });
  document.addEventListener("keydown", (event) =>
  {
    if (event.key === "Escape")
    {
      hide();
    }
  });
  document.addEventListener("scroll", hide, true);
})();
