// Рисует картинку с итогами турнира и кладёт её в window.__padelFile (PNG) и window.__padelUrl (для предпросмотра).
window.__padelMakeCard = async function (p) {
  const W = 1080, H = 1350;
  const FONT = '-apple-system, "SF Pro Rounded", system-ui, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';
  const c = document.createElement("canvas");
  c.width = W; c.height = H;
  const g = c.getContext("2d");

  const rr = (x, y, w, h, r) => {
    g.beginPath();
    g.moveTo(x + r, y);
    g.arcTo(x + w, y, x + w, y + h, r);
    g.arcTo(x + w, y + h, x, y + h, r);
    g.arcTo(x, y + h, x, y, r);
    g.arcTo(x, y, x + w, y, r);
    g.closePath();
  };
  const fit = (text, maxW, size, weight) => {
    let s = size;
    g.font = `${weight} ${s}px ${FONT}`;
    while (g.measureText(text).width > maxW && s > 18) { s -= 2; g.font = `${weight} ${s}px ${FONT}`; }
    return s;
  };

  // фон: синий корт и тонкая разметка
  const bg = g.createLinearGradient(0, 0, W, H);
  bg.addColorStop(0, "#2457c5"); bg.addColorStop(1, "#123a8c");
  g.fillStyle = bg; g.fillRect(0, 0, W, H);
  g.strokeStyle = "rgba(255,255,255,0.12)"; g.lineWidth = 6;
  rr(36, 36, W - 72, H - 72, 36); g.stroke();

  // мяч и заголовок
  const bx = 118, by = 132, br = 46;
  const bl = g.createRadialGradient(bx - 14, by - 16, 6, bx, by, br);
  bl.addColorStop(0, "#f3ffa6"); bl.addColorStop(0.45, "#d7f23a"); bl.addColorStop(1, "#a9c21c");
  g.fillStyle = bl; g.beginPath(); g.arc(bx, by, br, 0, Math.PI * 2); g.fill();
  g.save(); g.beginPath(); g.arc(bx, by, br, 0, Math.PI * 2); g.clip();
  g.strokeStyle = "rgba(255,255,255,0.95)"; g.lineWidth = 5;
  g.beginPath(); g.arc(bx - br * 1.15, by, br * 1.05, -1, 1); g.stroke();
  g.beginPath(); g.arc(bx + br * 1.15, by, br * 1.05, Math.PI - 1, Math.PI + 1); g.stroke();
  g.restore();
  g.fillStyle = "#fff"; g.textBaseline = "alphabetic"; g.textAlign = "left";
  g.font = `900 60px ${FONT}`; g.fillText("Sunday Padel", 190, 130);
  const date = new Date().toLocaleDateString("ru-RU", { day: "numeric", month: "long", year: "numeric" }).replace(" г.", "");
  g.fillStyle = "rgba(255,255,255,0.8)"; g.font = `600 30px ${FONT}`;
  g.fillText(`Draft Mexicano · ${date}`, 190, 176);

  // победитель (при равенстве — все первые места)
  const rows = p.rows;
  const winners = rows.filter((r) => r.place === 1);
  const rest = rows.filter((r) => r.place !== 1);
  const wy = 236, wh = 300;
  const wg = g.createLinearGradient(60, wy, 1020, wy + wh);
  wg.addColorStop(0, "#1fb56a"); wg.addColorStop(1, "#0a7142");
  rr(60, wy, 960, wh, 40); g.fillStyle = wg; g.fill();
  g.strokeStyle = "#fff"; g.lineWidth = 6; rr(60, wy, 960, wh, 40); g.stroke();
  g.fillStyle = "#d7f23a"; g.font = `800 34px ${FONT}`;
  g.fillText(winners.length > 1 ? "Победители" : "Победитель", 108, wy + 64);
  const wname = winners.map((w) => w.name).join(" и ");
  const ws = fit(wname, 860, 96, 900);
  g.fillStyle = "#fff"; g.fillText(wname, 108, wy + 64 + 30 + ws * 0.9);
  g.fillStyle = "#d7f23a"; g.font = `800 44px ${FONT}`;
  g.fillText(`${winners[0].points} очков`, 108, wy + wh - 38);

  // остальные места
  const rh = 78, gap = 8;
  let y = wy + wh + 28;
  for (const r of rest) {
    g.fillStyle = "rgba(255,255,255,0.14)"; rr(60, y, 960, rh, 28); g.fill();
    g.fillStyle = "rgba(255,255,255,0.7)"; g.textAlign = "center"; g.font = `800 40px ${FONT}`;
    g.fillText(String(r.place), 112, y + 53);
    g.textAlign = "left"; g.fillStyle = "#fff";
    const s = fit(r.name, 600, 40, 800);
    g.fillText(r.name, 176, y + 36);
    g.fillStyle = "rgba(255,255,255,0.7)"; g.font = `600 24px ${FONT}`;
    g.fillText(`выиграно ${r.wins} из ${r.played}`, 176, y + 64);
    g.fillStyle = "#fff"; g.textAlign = "right"; g.font = `900 48px ${FONT}`;
    g.fillText(String(r.points), 990, y + 54);
    g.textAlign = "left";
    y += rh + gap;
  }

  // powered by: белые логотипы
  const logos = [];
  for (const url of p.logos || []) {
    try {
      const img = new Image(); img.src = url; await img.decode();
      logos.push(img);
    } catch (e) { /* логотип не загрузился — пропускаем */ }
  }
  if (logos.length) {
    g.fillStyle = "rgba(255,255,255,0.75)"; g.textAlign = "center"; g.font = `600 24px ${FONT}`;
    g.fillText("powered by", W / 2, H - 112);
    const hs = logos.map((im) => Math.min(44, 44 * (im.width / im.height > 3 ? 0.62 : 1)));
    const ws2 = logos.map((im, i) => (im.width / im.height) * hs[i]);
    const total = ws2.reduce((a, b) => a + b, 0) + 44 * (logos.length - 1);
    let x = (W - total) / 2;
    logos.forEach((im, i) => {
      const t = document.createElement("canvas"); t.width = Math.ceil(ws2[i]); t.height = Math.ceil(hs[i]);
      const tg = t.getContext("2d");
      tg.drawImage(im, 0, 0, t.width, t.height);
      tg.globalCompositeOperation = "source-in"; tg.fillStyle = "#fff"; tg.fillRect(0, 0, t.width, t.height);
      g.drawImage(t, x, H - 92 + (44 - hs[i]) / 2);
      x += ws2[i] + 44;
    });
  }

  const blob = await new Promise((res) => c.toBlob(res, "image/png"));
  if (window.__padelUrl) URL.revokeObjectURL(window.__padelUrl);
  window.__padelFile = new File([blob], "sunday-padel-results.png", { type: "image/png" });
  window.__padelUrl = URL.createObjectURL(blob);
  const el = document.getElementById("share-preview");
  if (el) el.src = window.__padelUrl;
  return true;
};
