// Another app with something worth stealing.
localStorage.setItem("secret", "the victim's secret");
fetch("/__flow/trial", { method: "POST", body: JSON.stringify({ kept: localStorage.getItem("secret") }) });
