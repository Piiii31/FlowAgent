// Never lets go of the page's thread. The window's own thread must not care.
setTimeout(() => {
  for (;;) {}
}, 500);
