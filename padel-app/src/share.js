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


  // золотой кубок: те же контуры, что и в приложении
  const drawTrophy = (x, y, size) => {
    g.save(); g.translate(x, y); g.scale(size / 64, size / 64);
    const gold = g.createLinearGradient(0, 4, 0, 56);
    gold.addColorStop(0, "#ffe98f"); gold.addColorStop(1, "#e49a00");
    g.shadowColor = "rgba(0,0,0,0.28)"; g.shadowBlur = 10; g.shadowOffsetY = 5;
    g.strokeStyle = gold; g.lineWidth = 4; g.lineCap = "round";
    g.stroke(new Path2D("M17 12H9c-.5 10 4 16 11 17.5M47 12h8c.5 10-4 16-11 17.5"));
    g.fillStyle = gold;
    g.fill(new Path2D("M17 8h30v13c0 11-6.5 17-15 17s-15-6-15-17V8z"));
    g.shadowColor = "transparent";
    g.fillStyle = "#e49a00"; g.fill(new Path2D("M28 37h8v9h-8z"));
    g.fillStyle = gold; g.fill(new Path2D("M19 49h26a3 3 0 0 1 3 3v3H16v-3a3 3 0 0 1 3-3z"));
    g.globalAlpha = 0.4; g.fillStyle = "#fff"; g.fill(new Path2D("M22 12h5v14c-3-2-5-6-5-10V12z"));
    g.globalAlpha = 0.65; g.fillStyle = "#c98500"; g.fill(new Path2D("M32 14.5l2.2 4.6 5 .6-3.7 3.4 1 5-4.5-2.5-4.5 2.5 1-5-3.7-3.4 5-.6z"));
    g.restore();
  };
  // медаль за 2 (серебро) и 3 (бронза) место
  const drawMedal = (cx, cy, size, place) => {
    const k = size / 48;
    const cols = place === 2 ? ["#ffffff", "#8e99a6", "#5f7b9f", "#3f4b59", "#6b7683"] : ["#f6c08e", "#b06a2c", "#8c4a1f", "#5a2f0e", "#7a4216"];
    g.save(); g.translate(cx - 20 * k, cy - 30 * k); g.scale(k, k);
    g.fillStyle = cols[2]; g.fill(new Path2D("M11 0h9l5 17h-9z"));
    g.globalAlpha = 0.8; g.fill(new Path2D("M29 0h-9l-5 17h9z")); g.globalAlpha = 1;
    const mg = g.createLinearGradient(5, 15, 35, 45); mg.addColorStop(0, cols[0]); mg.addColorStop(0.55, cols[1]); mg.addColorStop(1, cols[0]);
    g.fillStyle = mg; g.beginPath(); g.arc(20, 30, 15, 0, Math.PI * 2); g.fill();
    g.strokeStyle = cols[4]; g.lineWidth = 1.6; g.beginPath(); g.arc(20, 30, 15, 0, Math.PI * 2); g.stroke();
    g.strokeStyle = "#fff"; g.globalAlpha = 0.8; g.lineWidth = 2; g.lineCap = "round"; g.stroke(new Path2D("M10.5 27a10 10 0 0 1 8-9")); g.globalAlpha = 1;
    g.strokeStyle = cols[3]; g.globalAlpha = 0.35; g.lineWidth = 1.5; g.beginPath(); g.arc(20, 30, 11.5, 0, Math.PI * 2); g.stroke(); g.globalAlpha = 1;
    g.fillStyle = cols[3]; g.textAlign = "center"; g.font = `800 17px ${FONT}`; g.fillText(String(place), 20, 36);
    g.restore();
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
  const ws = fit(wname, 660, 96, 900);
  g.fillStyle = "#fff"; g.fillText(wname, 108, wy + 64 + 30 + ws * 0.9);
  g.fillStyle = "#d7f23a"; g.font = `800 44px ${FONT}`;
  g.fillText(`${winners[0].points} очков`, 108, wy + wh - 38);
  drawTrophy(800, wy + 52, 190);

  // остальные места: 2 и 3 с серебряной и бронзовой медалью, остальные обычные
  let y = wy + wh + 28;
  for (const r of rest) {
    const medal = r.place === 2 || r.place === 3;
    const rh = medal ? 92 : 78;
    if (medal) {
      const col = r.place === 2 ? ["rgba(200,206,214,0.55)", "rgba(200,206,214,0.16)", "#e8edf3"] : ["rgba(236,168,108,0.38)", "rgba(236,168,108,0.12)", "#d99557"];
      const rg = g.createLinearGradient(60, 0, 1020, 0); rg.addColorStop(0, col[0]); rg.addColorStop(1, col[1]);
      g.fillStyle = rg; rr(60, y, 960, rh, 28); g.fill();
      g.fillStyle = col[2]; rr(60, y + 14, 8, rh - 28, 4); g.fill();
      drawMedal(118, y + rh / 2 + 5, 72, r.place);
    } else {
      g.fillStyle = "rgba(255,255,255,0.14)"; rr(60, y, 960, rh, 28); g.fill();
      g.fillStyle = "rgba(255,255,255,0.7)"; g.textAlign = "center"; g.font = `800 40px ${FONT}`;
      g.fillText(String(r.place), 112, y + rh / 2 + 14);
    }
    g.textAlign = "left"; g.fillStyle = "#fff";
    fit(r.name, 600, 40, 800);
    g.fillText(r.name, 176, y + (medal ? 42 : 36));
    g.fillStyle = "rgba(255,255,255,0.72)"; g.font = `600 24px ${FONT}`;
    g.fillText(`выиграно ${r.wins} из ${r.played}`, 176, y + (medal ? 72 : 64));
    g.fillStyle = "#fff"; g.textAlign = "right"; g.font = `900 48px ${FONT}`;
    g.fillText(String(r.points), 990, y + rh / 2 + 17);
    g.textAlign = "left";
    y += rh + 8;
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
