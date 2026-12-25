// Everything that a canvas can draw, on one page: text, lines, gradients,
// pictures, shadows, clips and ways to mix colors.
import * as THREE from "three";

const [WIDTH, HEIGHT] = [960, 540];
const canvas = document.createElement("canvas");
[canvas.width, canvas.height] = [WIDTH, HEIGHT];
const c = canvas.getContext("2d");

function box(x, y, title, draw) {
  c.save();
  c.translate(x * 160, y * 135);
  c.fillStyle = "#1d2733";
  c.fillRect(4, 4, 152, 127);
  c.save();
  c.beginPath();
  c.rect(4, 4, 152, 110);
  c.clip();
  draw();
  c.restore();
  c.fillStyle = "#9fb3c8";
  c.font = "11px Arial, sans-serif";
  c.textAlign = "center";
  c.fillText(title, 80, 126);
  c.restore();
}
const spots = (run) => { for (let i = 0; i < 4; i++) run(22 + i * 38, i); };

box(0, 0, "fonts", () => {
  c.fillStyle = "#ffd166";
  c.font = "30px Impact, sans-serif";
  c.fillText("Impact 42", 12, 38);
  c.fillStyle = "white";
  c.font = "italic 18px Georgia, serif";
  c.fillText("Georgia, leaning", 12, 62);
  c.font = "bold 16px Arial";
  c.fillText("Bold Ärger ñ €", 12, 84);
  c.font = "13px Consolas, monospace";
  c.fillText("let x = 10;", 12, 104);
});
box(1, 0, "align and baseline", () => {
  c.strokeStyle = "#ef476f";
  c.beginPath();
  c.moveTo(80, 6); c.lineTo(80, 112);
  c.moveTo(6, 92); c.lineTo(154, 92);
  c.stroke();
  c.fillStyle = "white";
  c.font = "16px Arial";
  ["left", "center", "right"].forEach((way, i) => {
    c.textAlign = way;
    c.fillText(way, 80, 24 + i * 20);
  });
  c.textAlign = "left";
  c.font = "13px Arial";
  let x = 8;
  for (const base of ["top", "middle", "bottom", "hanging"]) {
    c.textBaseline = base;
    c.fillText("xgT", x, 92);
    x += 36;
  }
});
box(2, 0, "edges, spacing, width", () => {
  c.font = "bold 34px Arial";
  c.lineWidth = 6;
  c.lineJoin = "round";
  c.strokeStyle = "#073b4c";
  c.strokeText("SCORE", 14, 42);
  const shine = c.createLinearGradient(0, 16, 0, 42);
  shine.addColorStop(0, "#fff3b0");
  shine.addColorStop(1, "#e09f3e");
  c.fillStyle = shine;
  c.fillText("SCORE", 14, 42);
  c.font = "14px Arial";
  c.fillStyle = "white";
  c.letterSpacing = "5px";
  c.fillText("SPACED", 14, 66);
  c.letterSpacing = "0px";
  c.fillText("made to fit into a small place", 14, 86, 120);
  const { width } = c.measureText("measured");
  c.fillText("measured", 14, 106);
  c.fillRect(14 + width + 4, 96, 10, 10);
});
box(3, 0, "lines", () => {
  c.strokeStyle = "#06d6a0";
  c.lineWidth = 10;
  ["miter", "round", "bevel"].forEach((join, i) => {
    c.lineJoin = join;
    c.lineCap = ["butt", "round", "square"][i];
    c.beginPath();
    c.moveTo(20 + i * 46, 52); c.lineTo(36 + i * 46, 20); c.lineTo(52 + i * 46, 52);
    c.stroke();
  });
  c.lineWidth = 3;
  c.lineCap = "butt";
  c.setLineDash([10, 5]);
  c.beginPath();
  c.moveTo(12, 76); c.bezierCurveTo(50, 50, 100, 110, 148, 72);
  c.stroke();
  c.setLineDash([0, 6]);
  c.lineCap = "round";
  c.strokeRect(14, 92, 130, 12);
});
box(4, 0, "curves", () => {
  c.fillStyle = "#118ab2";
  c.beginPath(); c.arc(36, 38, 24, 0, Math.PI * 1.5); c.fill();
  c.beginPath(); c.ellipse(108, 38, 38, 16, 0.5, 0, Math.PI * 2); c.fill();
  c.fillStyle = "#ffd166";
  c.beginPath(); c.roundRect(12, 74, 60, 32, [2, 16, 8, 0]); c.fill();
  c.beginPath(); c.moveTo(90, 106); c.quadraticCurveTo(120, 50, 148, 106); c.closePath(); c.fill();
  c.strokeStyle = "white";
  c.beginPath(); c.moveTo(80, 70); c.arcTo(148, 70, 148, 106, 20); c.lineTo(148, 106); c.stroke();
});
box(5, 0, "an SVG path, evenodd", () => {
  c.save();
  c.translate(10, 14); c.scale(3, 3);
  c.fillStyle = "#ef476f";
  c.fill(new Path2D("M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"));
  c.restore();
  c.fillStyle = "#ffd166";
  c.beginPath();
  for (let i = 0; i < 5; i++) c.lineTo(118 + 32 * Math.sin(i * 4 * Math.PI / 5), 52 - 32 * Math.cos(i * 4 * Math.PI / 5));
  c.closePath();
  c.fill("evenodd");
});
box(0, 1, "gradients", () => {
  const line = c.createLinearGradient(12, 0, 148, 0);
  [["#ef476f", 0], ["#ffd16680", 0.5], ["#118ab2", 1]].forEach(([color, at]) => line.addColorStop(at, color));
  c.fillStyle = line; c.fillRect(12, 12, 136, 26);
  const ball = c.createRadialGradient(34, 66, 2, 44, 76, 30);
  ball.addColorStop(0, "white"); ball.addColorStop(1, "#073b4c");
  c.fillStyle = ball; c.beginPath(); c.arc(44, 76, 30, 0, 7); c.fill();
  const turn = c.createConicGradient(0, 114, 76);
  turn.addColorStop(0, "red"); turn.addColorStop(0.5, "lime"); turn.addColorStop(1, "blue");
  c.fillStyle = turn; c.beginPath(); c.arc(114, 76, 30, 0, 7); c.fill();
});
box(1, 1, "shadows", () => {
  c.shadowColor = "#000"; c.shadowBlur = 10; c.shadowOffsetX = 5; c.shadowOffsetY = 5;
  c.fillStyle = "#06d6a0"; c.fillRect(18, 16, 50, 38);
  c.shadowColor = "#ffd166"; c.shadowBlur = 18; c.shadowOffsetX = c.shadowOffsetY = 0;
  c.fillStyle = "white"; c.font = "bold 26px Arial"; c.fillText("GLOW", 14, 92);
  c.shadowBlur = 0; c.shadowOffsetX = 4; c.shadowOffsetY = 4; c.shadowColor = "#ef476f80";
  c.beginPath(); c.arc(116, 34, 18, 0, 7); c.fill();
});
box(2, 1, "clips", () => {
  c.save();
  c.beginPath(); c.arc(56, 56, 40, 0, 7); c.clip();
  c.beginPath(); c.rect(30, 0, 120, 200); c.clip();
  c.fillStyle = "#ffd166"; c.fillRect(0, 0, 160, 110);
  c.fillStyle = "#073b4c"; for (let i = 0; i < 12; i++) c.fillRect(0, i * 12, 160, 5);
  c.restore();
  c.fillStyle = "#06d6a0"; c.fillRect(112, 20, 30, 70);
});
const small = document.createElement("canvas");
[small.width, small.height] = [32, 32];
const s = small.getContext("2d");
for (let i = 0; i < 16; i++) {
  s.fillStyle = `hsl(${i * 22}, 80%, ${40 + i * 2}%)`;
  s.fillRect((i % 4) * 8, (i >> 2) * 8, 8, 8);
}
box(3, 1, "pictures of a canvas", () => {
  c.drawImage(small, 10, 10);
  c.drawImage(small, 50, 10, 48, 48);
  c.imageSmoothingEnabled = false;
  c.drawImage(small, 8, 8, 16, 16, 104, 10, 48, 48);
  c.imageSmoothingEnabled = true;
  c.save(); c.translate(36, 84); c.rotate(0.5); c.globalAlpha = 0.6; c.drawImage(small, -20, -20, 40, 40); c.restore();
  c.drawImage(small, 74, 70, 12, 12);
  c.fillStyle = c.createPattern(small, "repeat"); c.save(); c.translate(100, 68); c.scale(0.5, 0.5); c.fillRect(0, 0, 100, 76); c.restore();
});
box(4, 1, "pixels", () => {
  const pixels = c.createImageData(60, 40);
  for (let i = 0; i < 2400; i++) pixels.data.set([(i % 60) * 4, Math.floor(i / 60) * 6, 120, 255], i * 4);
  c.putImageData(pixels, 4 * 160 + 14, 135 + 14);
  const part = c.getImageData(4 * 160 + 14, 135 + 14, 30, 40);
  for (let i = 0; i < part.data.length; i += 4) part.data[i] = 255 - part.data[i];
  c.putImageData(part, 4 * 160 + 90, 135 + 14);
  c.filter = "blur(3px)"; c.fillStyle = "#ffd166"; c.fillRect(20, 68, 40, 32);
  c.filter = "saturate(0.2) brightness(1.3)"; c.fillStyle = "#ef476f"; c.fillRect(90, 68, 40, 32);
});
const word = document.createElement("canvas");
[word.width, word.height] = [140, 100];
const w = word.getContext("2d");
box(5, 1, "cut out", () => {
  w.fillStyle = "#118ab2"; w.fillRect(0, 0, 140, 100);
  w.globalCompositeOperation = "destination-out";
  w.font = "bold 40px Arial"; w.textAlign = "center"; w.fillText("CUT", 70, 46);
  w.globalCompositeOperation = "source-atop";
  w.fillStyle = "#ffd166"; w.fillRect(0, 60, 70, 40);
  w.globalCompositeOperation = "destination-in";
  w.fillStyle = "black"; w.beginPath(); w.roundRect(0, 0, 140, 100, 20); w.fill();
  c.drawImage(word, 10, 9);
});
const MODES = [
  "source-over", "lighter", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light",
  "soft-light", "difference", "exclusion", "xor", "source-atop", "destination-over", "destination-out", "source-in", "source-out", "destination-in", "destination-atop", "copy",
];
MODES.forEach((mode, i) => {
  const one = document.createElement("canvas");
  [one.width, one.height] = [76, 60];
  const o = one.getContext("2d");
  o.fillStyle = "#e0703a"; o.fillRect(4, 4, 44, 36);
  o.globalCompositeOperation = mode;
  o.fillStyle = "rgba(60, 150, 230, 0.8)"; o.beginPath(); o.arc(48, 36, 22, 0, 7); o.fill();
  const [x, y] = [(i % 12) * 80 + 2, 272 + Math.floor(i / 12) * 80];
  c.fillStyle = "#1d2733"; c.fillRect(x, y, 76, 76);
  c.drawImage(one, x, y);
  c.fillStyle = "#9fb3c8"; c.font = "9px Arial"; c.textAlign = "center"; c.fillText(mode, x + 38, y + 72);
});
c.textAlign = "left";
c.save();
c.translate(20, 500);
c.transform(1, -0.08, 0.3, 1, 0, 0);
c.font = "900 44px 'Arial Black', Arial"; c.fillStyle = "#ffd166"; c.fillText("Turned & leaning", 0, 0);
c.restore();
c.font = "9px Arial"; c.fillStyle = "white"; c.fillText("Small text of nine pixels has to stay readable, as it is on signs and labels.", 470, 470);
c.font = "600 22px 'Trebuchet MS', sans-serif"; c.fillText("Trebuchet 600 — “quoted” 1234567890", 470, 500);
c.font = "20px Arial"; c.fillText("Привет Γειά 你好", 470, 526);

const scene = new THREE.Scene();
const camera = new THREE.OrthographicCamera(-WIDTH / 2, WIDTH / 2, HEIGHT / 2, -HEIGHT / 2, 0, 10);
camera.position.z = 5;
const map = new THREE.CanvasTexture(canvas);
map.colorSpace = THREE.SRGBColorSpace;
map.generateMipmaps = false;
map.minFilter = THREE.LinearFilter;
scene.add(new THREE.Mesh(new THREE.PlaneGeometry(WIDTH, HEIGHT), new THREE.MeshBasicMaterial({ map })));
const renderer = new THREE.WebGLRenderer();
renderer.setClearColor(0x0b1016);
renderer.setSize(innerWidth, innerHeight);
document.body.appendChild(renderer.domElement);
scene.background = new THREE.Color(0x0b1016);
renderer.setAnimationLoop(() => renderer.render(scene, camera));
