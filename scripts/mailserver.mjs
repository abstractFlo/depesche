// A mail server for trying the app out: IMAP on localhost:3143, SMTP on localhost:3025, both without encryption.
// It keeps everything in memory, so each start brings the same mailboxes back (scripts/mailserver/mailboxes.mjs).
import { execFileSync } from "node:child_process";
import { connect } from "node:net";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import { ACCOUNTS, FOLDERS, mailbox } from "./mailserver/mailboxes.mjs";

const CONTAINER = "depesche-mailserver";
const IMAP_PORT = 3143;
const SMTP_PORT = 3025;

function docker(...args) {
  return execFileSync("docker", args, { cwd: "/", stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" });
}

/** Just enough IMAP to fill a mailbox. */
class Imap {
  static async connect(port) {
    const socket = connect(port, "127.0.0.1");
    const imap = new Imap(socket);
    await imap.nextLine();
    return imap;
  }

  constructor(socket) {
    this.socket = socket;
    this.lines = createInterface({ input: socket })[Symbol.asyncIterator]();
    this.count = 0;
  }

  async nextLine() {
    const { value, done } = await this.lines.next();
    if (done) throw new Error("the server closed the connection");
    return value;
  }

  async run(command, literal) {
    const tag = `a${++this.count}`;
    this.socket.write(`${tag} ${command}\r\n`);
    for (;;) {
      const line = await this.nextLine();
      if (line.startsWith("+")) this.socket.write(Buffer.concat([literal, Buffer.from("\r\n")]));
      else if (line.startsWith(`${tag} OK`)) return;
      else if (line.startsWith(`${tag} `)) throw new Error(`${command.split(" ")[0]}: ${line}`);
    }
  }

  close() {
    this.socket.destroy();
  }
}

async function connectWhenReady() {
  for (let attempt = 0; attempt < 100; attempt++) {
    try {
      return await Imap.connect(IMAP_PORT);
    } catch {
      await sleep(300);
    }
  }
  throw new Error("the mail server did not start");
}

function internalDate(date) {
  const [, day, month, year, time] = /^\w+, (\d+) (\w+) (\d+) ([\d:]+)/.exec(date.toUTCString());
  return `"${day}-${month}-${year} ${time} +0000"`;
}

async function fill(account) {
  const imap = await connectWhenReady();
  await imap.run(`LOGIN "${account.address}" "${account.password}"`);
  for (const folder of FOLDERS) await imap.run(`CREATE "${folder}"`);
  const messages = mailbox(account);
  for (const { folder, flags, date, source } of messages) {
    await imap.run(`APPEND "${folder}" (${flags.join(" ")}) ${internalDate(date)} {${source.length}}`, source);
  }
  imap.close();
  console.log(`${account.address}: ${messages.length} messages`);
}

try {
  docker("rm", "--force", CONTAINER);
} catch {
  // it was not there
}
const users = ACCOUNTS.map(({ address, password }) => `${address.split("@")[0]}:${password}@${address.split("@")[1]}`).join(",");
const options = ["-Dgreenmail.setup.test.smtp", "-Dgreenmail.setup.test.imap", "-Dgreenmail.hostname=0.0.0.0", `-Dgreenmail.users=${users}`, "-Dgreenmail.users.login=email"];
docker("run", "--detach", "--rm", "--name", CONTAINER, "--publish", `127.0.0.1:${IMAP_PORT}:3143`, "--publish", `127.0.0.1:${SMTP_PORT}:3025`, "--env", `GREENMAIL_OPTS=${options.join(" ")}`, "greenmail/standalone:2.1.8");
for (const account of ACCOUNTS) await fill(account);
console.log(`IMAP localhost:${IMAP_PORT}, SMTP localhost:${SMTP_PORT}. Accounts: scripts/mailserver/mailboxes.mjs. Stop: docker stop ${CONTAINER}`);
