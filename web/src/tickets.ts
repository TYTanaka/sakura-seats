const page = location.pathname.split("/")[1];

if (page === "buy" || page === "checkout") {
  void import("./booking");
} else if (page === "history") {
  void import("./history");
} else {
  void import("../assets/site.js");
}
