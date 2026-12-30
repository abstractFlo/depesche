// The mail of the test server's accounts. Dates count back from now, so the lists always look current.
export const ACCOUNTS = [
  { address: "anna@privat.test", password: "test-anna", name: "Anna Berger", kind: "private" },
  { address: "anna.berger@studio-nord.test", password: "test-studio", name: "Anna Berger", kind: "work" },
];

export const FOLDERS = ["Drafts", "Sent", "Archive", "Junk", "Trash", "Projekte", "Projekte.Website", "Projekte.Messe &- Events", "Rechnungen"];

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const encodeWord = (text) => (/^[\x20-\x7e]*$/.test(text) ? text : `=?utf-8?B?${Buffer.from(text).toString("base64")}?=`);
const base64Lines = (content) => Buffer.from(content).toString("base64").replace(/.{76}/g, "$&\r\n");
const person = ([name, address]) => `${/^[\w .-]+$/.test(name) ? name : encodeWord(name)} <${address}>`;

function part(type, content, headers = []) {
  return [`Content-Type: ${type}`, "Content-Transfer-Encoding: base64", ...headers, "", base64Lines(content)].join("\r\n");
}

function multipart(kind, parts) {
  const boundary = `=_${kind}_${Math.random().toString(36).slice(2)}`;
  return [`Content-Type: multipart/${kind}; boundary="${boundary}"`, "", ...parts.flatMap((content) => [`--${boundary}`, content]), `--${boundary}--`, ""].join("\r\n");
}

function body({ text, html, inline = [], files = [] }) {
  let content = text && part("text/plain; charset=utf-8", text);
  if (html) {
    let page = part("text/html; charset=utf-8", html);
    if (inline.length) page = multipart("related", [page, ...inline.map(({ id, type, content }) => part(type, content, [`Content-ID: <${id}>`, "Content-Disposition: inline"]))]);
    content = content ? multipart("alternative", [content, page]) : page;
  }
  if (!files.length) return content;
  return multipart("mixed", [content, ...files.map(({ name, type, content }) => part(`${type}; name="${encodeWord(name)}"`, content, [`Content-Disposition: attachment; filename="${encodeWord(name)}"`]))]);
}

function message({ id, from, to, cc, subject, ago, folder = "INBOX", flags = ["\\Seen"], references = [], ...content }) {
  const date = new Date(Date.now() - ago);
  const headers = [
    `Message-ID: <${id}@mail.test>`,
    `Date: ${date.toUTCString().replace("GMT", "+0000")}`,
    `From: ${person(from)}`,
    `To: ${to.map(person).join(", ")}`,
    cc && `Cc: ${cc.map(person).join(", ")}`,
    `Subject: ${encodeWord(subject)}`,
    references.length && `References: ${references.map((reference) => `<${reference}@mail.test>`).join(" ")}`,
    references.length && `In-Reply-To: <${references.at(-1)}@mail.test>`,
    "MIME-Version: 1.0",
  ].filter(Boolean);
  return { folder, flags, date, source: Buffer.from(`${headers.join("\r\n")}\r\n${body(content)}`) };
}

const SKETCH = `<svg xmlns="http://www.w3.org/2000/svg" width="560" height="220"><rect width="560" height="220" fill="#eef2f7"/><rect x="24" y="24" width="150" height="172" rx="8" fill="#c9d6e6"/><rect x="190" y="24" width="346" height="80" rx="8" fill="#7f9cc0"/><rect x="190" y="118" width="165" height="78" rx="8" fill="#c9d6e6"/><rect x="371" y="118" width="165" height="78" rx="8" fill="#c9d6e6"/></svg>`;

const NEWSLETTER = `<!doctype html><html><head><style>.button{background:#1f5f4a;color:#ffffff;padding:12px 22px;text-decoration:none;border-radius:4px;display:inline-block}h1{font-family:Georgia,serif}</style></head>
<body style="margin:0;background:#f3efe6"><script>document.body.innerHTML = "unsafe"</script>
<table width="100%" cellpadding="0" cellspacing="0" bgcolor="#f3efe6"><tr><td align="center" style="padding:28px 12px">
<table width="600" cellpadding="0" cellspacing="0" bgcolor="#ffffff" style="font-family:Arial,sans-serif;color:#2b2b2b">
<tr><td style="padding:28px 36px;background:#1f5f4a;color:#fff;font-family:Georgia,serif;font-size:22px">Buchhandlung am Hafen</td></tr>
<tr><td><img src="https://picsum.photos/seed/hafen/600/240" width="600" height="240" alt="Unser Schaufenster im Winter" style="display:block"></td></tr>
<tr><td style="padding:30px 36px"><h1 style="margin:0 0 12px;font-size:26px">Lesungen im Januar</h1>
<p style="line-height:1.6">Drei Abende, drei Debüts: Am 14. liest Mara Lindqvist, am 21. Jonas Feld und am 28. Ela Sommer. Der Eintritt ist frei, Plätze gibt es etwa vierzig.</p>
<p style="padding:8px 0"><a class="button" href="https://example.org/lesungen">Platz reservieren</a></p></td></tr>
<tr><td style="padding:18px 36px;font-size:12px;color:#777;border-top:1px solid #eee">Hafenstraße 12 · <a href="https://example.org/abmelden" style="color:#777">Abmelden</a></td></tr>
</table></td></tr></table></body></html>`;

const INVOICE_PDF = "%PDF-1.1\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]>>endobj\ntrailer<</Root 1 0 R>>\n";

function privateMail(me) {
  const jonas = ["Jonas Feldmann", "jonas.feldmann@mail.test"];
  const mum = ["Renate Berger", "renate@familie.test"];
  const lea = ["Lea Özdemir", "lea.oezdemir@mail.test"];
  return [
    message({ id: "huette-1", from: jonas, to: [me, lea], subject: "Hütte im Februar", ago: 3 * DAY, text: "Hallo ihr zwei,\n\ndie Hütte im Allgäu wäre vom 13. bis 16. Februar frei. 96 Euro pro Nacht, vier Betten, Kamin.\n\nSoll ich zusagen? Ich müsste es bis Freitag wissen.\n\nJonas" }),
    message({ id: "huette-2", from: lea, to: [jonas, me], subject: "Re: Hütte im Februar", ago: 2 * DAY + 5 * HOUR, references: ["huette-1"], text: "Ich bin dabei! Kann aber erst am Samstagvormittag kommen.\n\nLea\n\nJonas Feldmann schrieb:\n> Hallo ihr zwei,\n>\n> die Hütte im Allgäu wäre vom 13. bis 16. Februar frei.\n> 96 Euro pro Nacht, vier Betten, Kamin." }),
    message({ id: "huette-3", from: me, to: [jonas, lea], subject: "Re: Hütte im Februar", ago: 2 * DAY, folder: "Sent", references: ["huette-1", "huette-2"], html: "<p>Passt bei mir auch, sag gern zu.</p><p>Ich bringe die Schneeschuhe mit. Anfahrt am besten über Immenstadt, siehe <a href=\"https://example.org/karte\">Karte</a>.</p><p>Anna</p>", text: "Passt bei mir auch, sag gern zu." }),
    message({ id: "huette-4", from: jonas, to: [me, lea], subject: "Re: Hütte im Februar", ago: 38 * MINUTE, flags: ["\\Flagged"], references: ["huette-1", "huette-2", "huette-3"], html: "<p>Gebucht! 🎉</p><p>Wir teilen durch drei, das sind <b>96 € für jeden</b>. Einkaufen würde ich vorher:</p><ul><li>Frühstück für drei Tage</li><li>Zutaten für Käsespätzle</li><li>Feuerholz gibt es vor Ort</li></ul><p>Jonas</p><blockquote type=\"cite\"><p>Passt bei mir auch, sag gern zu.</p><p>Ich bringe die Schneeschuhe mit.</p></blockquote>", text: "Gebucht!" }),
    message({ id: "buch", from: ["Buchhandlung am Hafen", "post@hafenbuch.test"], to: [me], subject: "Lesungen im Januar", ago: 2 * HOUR, flags: [], html: NEWSLETTER, text: "Lesungen im Januar: 14., 21. und 28., Eintritt frei." }),
    message({ id: "mama", from: mum, to: [me], subject: "Silvester", ago: 5 * HOUR, flags: [], text: "Liebe Anna,\n\nkommt ihr morgen schon zum Kaffee oder erst abends? Papa will das Raclette aufbauen und fragt, ob ihr den zweiten Grill mitbringt.\n\nUnd bitte denk an die Fotos vom Herbst.\n\nKuss\nMama" }),
    message({ id: "bahn", from: ["Bahnreisen", "buchung@bahnreisen.test"], to: [me], subject: "Ihre Buchung: Hamburg nach Kempten, 13. Februar", ago: 26 * HOUR, html: "<h2>Ihre Reise</h2><table cellpadding=\"6\"><tr><td><b>Ab</b></td><td>13.02. 07:24 Hamburg-Altona, Gleis 8</td></tr><tr><td><b>An</b></td><td>13.02. 14:51 Kempten (Allgäu) Hbf</td></tr><tr><td><b>Platz</b></td><td>Wagen 7, Platz 54, Fenster</td></tr></table><p>Ihr Ticket finden Sie im Anhang.</p>", text: "Ihre Reise am 13.02.", files: [{ name: "Ticket Hamburg-Kempten.pdf", type: "application/pdf", content: INVOICE_PDF }] }),
    message({ id: "strom", from: ["Stadtwerke Kundenservice", "service@stadtwerke.test"], to: [me], subject: "Ihre Jahresabrechnung liegt bereit", ago: 6 * DAY, flags: ["\\Seen"], text: "Guten Tag Anna Berger,\n\nIhre Jahresabrechnung liegt für Sie bereit. Sie erhalten eine Gutschrift von 41,18 Euro.\n\nMehr dazu: https://example.org/kundenkonto\n\nFreundliche Grüße\nIhre Stadtwerke\n\n-- \nStadtwerke, Kundenservice\nTelefon 040 0000 000", files: [{ name: "Jahresabrechnung für Anna Berger.pdf", type: "application/pdf", content: INVOICE_PDF }] }),
    message({ id: "chor", from: ["Chor Altona", "vorstand@chor-altona.test"], to: [me], subject: "Probenplan bis Ostern", ago: 9 * DAY, text: "Hallo zusammen,\n\ndie Proben beginnen wieder am 7. Januar, immer mittwochs um 19:30 Uhr.\n\nBis dann!" }),
    message({ id: "spam", from: ["Gewinnzentrale", "win@lotterie.test"], to: [me], subject: "Sie haben gewonnen!!!", ago: 3 * HOUR, folder: "Junk", flags: [], text: "Klicken Sie hier." }),
    message({ id: "alt", from: jonas, to: [me], subject: "Fahrrad zu verkaufen", ago: 40 * DAY, folder: "Archive", text: "Kennst du jemanden, der ein Rennrad sucht? Rahmen 54, 350 Euro." }),
  ];
}

function workMail(me) {
  const tom = ["Tom Hagen", "tom.hagen@studio-nord.test"];
  const mia = ["Mia Sørensen", "mia@studio-nord.test"];
  const client = ["Dr. Claudia Reuter", "reuter@museum-kueste.test"];
  return [
    message({ id: "web-1", from: client, to: [me], cc: [tom], subject: "Relaunch Museumswebsite: offene Punkte", ago: 4 * DAY, text: "Liebe Frau Berger,\n\nvielen Dank für die gute Präsentation. Drei Punkte sind bei uns noch offen:\n\n1. Kann der Kalender auch wiederkehrende Führungen?\n2. Wer pflegt die englischen Texte?\n3. Wann sehen wir die Startseite auf dem Telefon?\n\nMit freundlichen Grüßen\nClaudia Reuter" }),
    message({ id: "web-2", from: me, to: [client], cc: [tom], subject: "Re: Relaunch Museumswebsite: offene Punkte", ago: 3 * DAY + 2 * HOUR, folder: "Sent", references: ["web-1"], text: "Liebe Frau Reuter,\n\nzu 1: ja, auch mit Ausnahmen an Feiertagen.\nZu 2 und 3 melde ich mich morgen mit Tom.\n\nViele Grüße\nAnna Berger" }),
    message({ id: "web-3", from: tom, to: [me, client], subject: "Re: Relaunch Museumswebsite: offene Punkte", ago: 70 * MINUTE, flags: [], references: ["web-1", "web-2"], html: "<p>Hallo zusammen,</p><p>hier der Aufbau der Startseite für schmale Bildschirme. Der Kalender rückt nach oben, die Sammlung folgt darunter:</p><p><img src=\"cid:skizze@studio\" alt=\"Skizze der Startseite\" width=\"560\"></p><p>Die Texte übernimmt Mia, die ersten Seiten stehen bis zum <b>16. Januar</b>.</p><p>Viele Grüße<br>Tom</p>", text: "Hier der Aufbau der Startseite.", inline: [{ id: "skizze@studio", type: "image/svg+xml", content: SKETCH }], files: [{ name: "Zeitplan Relaunch.txt", type: "text/plain", content: "Texte: 16.01.\nAbnahme: 30.01.\n" }] }),
    message({ id: "standup", from: mia, to: [me, tom], subject: "Montag erst um 10", ago: 20 * MINUTE, flags: [], text: "Moin,\n\nich bin am Montag erst um 10 im Studio, der Handwerker kommt. Startet ruhig ohne mich.\n\nMia" }),
    message({ id: "angebot", from: ["Druckerei Petersen", "angebot@druck-petersen.test"], to: [me], subject: "Angebot 2207: Broschüre, 48 Seiten", ago: 8 * HOUR, flags: ["\\Flagged"], text: "Sehr geehrte Frau Berger,\n\nanbei unser Angebot über 2.000 Broschüren, 48 Seiten, Klebebindung.\n\nEs gilt bis zum 15. Januar.\n\nMit freundlichen Grüßen\nHauke Petersen", files: [{ name: "Angebot-2207.pdf", type: "application/pdf", content: INVOICE_PDF }, { name: "Papiermuster.txt", type: "text/plain", content: "Naturpapier 120 g\nBilderdruck 135 g\n" }] }),
    message({ id: "urlaub", from: mia, to: [me], subject: "Urlaub im März", ago: 2 * DAY + 3 * HOUR, text: "Hi Anna, ich würde gern vom 9. bis 20. März freinehmen. Passt das mit dem Messetermin?" }),
    message({ id: "server", from: ["Hosting Monitor", "alarm@hosting.test"], to: [me], subject: "Zertifikat läuft in 14 Tagen ab", ago: 30 * HOUR, flags: [], text: "Das Zertifikat für museum-kueste.test läuft in 14 Tagen ab.\n\nAutomatische Verlängerung: aktiv" }),
    message({ id: "typo", from: tom, to: [me], subject: "Schriften für die Website", ago: 12 * DAY, folder: "Projekte.Website", text: "Ich habe drei Paare ausprobiert, mein Favorit ist Nummer zwei." }),
    message({ id: "messe", from: ["Messe Service", "aussteller@messe.test"], to: [me], subject: "Standplan Halle 4", ago: 15 * DAY, folder: "Projekte.Messe &- Events", text: "Ihr Stand: Halle 4, B 17." }),
    message({ id: "rechnung", from: ["Schriftenhaus", "rechnung@schriftenhaus.test"], to: [me], subject: "Rechnung 88213", ago: 20 * DAY, folder: "Rechnungen", text: "Rechnung über 240,00 Euro.", files: [{ name: "Rechnung-88213.pdf", type: "application/pdf", content: INVOICE_PDF }] }),
  ];
}

export function mailbox({ kind, name, address }) {
  return kind === "private" ? privateMail([name, address]) : workMail([name, address]);
}
