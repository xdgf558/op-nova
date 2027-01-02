"use strict";
const fs = require("node:fs"), path = require("node:path");
const root = path.resolve(__dirname, "../..");
const read = file => fs.readFileSync(path.resolve(__dirname, file), "utf8");

function build(sample) {
  const files = sample ? [sample] : ["camp", "bunker"].map(name =>
    path.join(root, "examples/station-04/content", name + ".json"));
  const pack = files.map(file => JSON.parse(read(file)));
  if (!pack[0]?.maps?.length) throw Error("起始包中至少需要一张地图");
  const image = file => fs.readFileSync(path.join(root,"assets",file)).toString("base64");
  const parts = {
    mark: image("nova-mark.png"),
    studio: image("studio/beacon.jpg"),
    style: read("editor.css"),
    catalog: read("../../native/browser/station/catalog.js"),
    sample: JSON.stringify(pack).replaceAll("<", "\\u003c"),
    editor: read("editor.js")
  };
  return read("index.html").replace(/@@(\w+)@@/g, (_, name) => parts[name]);
}

if (require.main === module) {
  const file = path.join(root, "target/station-map.html");
  fs.mkdirSync(path.dirname(file), {recursive: true});
  fs.writeFileSync(file, build(process.argv[2] && path.resolve(process.argv[2])));
  console.log(file);
}
module.exports = build;
