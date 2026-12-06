import { describe, expect, it } from "vitest";

import {
  GREEN,
  GREY,
  IDLE_BAR,
  RED,
  YELLOW,
  ago,
  extractInviteToken,
  formatBytes,
  formatDiagReport,
  formatLoss,
  formatSpeed,
  formatUptime,
  pathLabel,
  pingView,
  rttBarHeight,
  rttColor,
  rttStats,
  shortId,
} from "./format";
import type { Diag } from "./types";

describe("pingView", () => {
  it("показывает многоточие, пока пинг неизвестен", () => {
    expect(pingView(0)).toEqual({ level: 0, col: GREY, txt: "…" });
  });

  it("держит границы шкалы там же, где цвет", () => {
    expect(pingView(54)).toMatchObject({ level: 4, col: GREEN });
    expect(pingView(55)).toMatchObject({ level: 3, col: GREEN });
    expect(pingView(109)).toMatchObject({ level: 3, col: GREEN });
    expect(pingView(110)).toMatchObject({ level: 2, col: YELLOW });
    expect(pingView(184)).toMatchObject({ level: 2, col: YELLOW });
    expect(pingView(185)).toMatchObject({ level: 1, col: RED });
  });

  it("подписывает пинг миллисекундами", () => {
    expect(pingView(42).txt).toBe("42 ms");
  });
});

describe("rttColor / rttBarHeight", () => {
  it("красит столбик по той же шкале, что и pingView", () => {
    expect(rttColor(0)).toBe(IDLE_BAR);
    expect(rttColor(109)).toBe(GREEN);
    expect(rttColor(110)).toBe(YELLOW);
    expect(rttColor(185)).toBe(RED);
  });

  it("держит высоту столбика в пределах 6..100 %", () => {
    expect(rttBarHeight(0)).toBe(6);
    expect(rttBarHeight(125)).toBe(50);
    // потолок шкалы — 250 мс, всё что выше упирается в 100 %
    expect(rttBarHeight(9999)).toBe(100);
  });
});

describe("pathLabel", () => {
  it("переводит вид пути", () => {
    expect(pathLabel("direct")).toContain("напрямую");
    expect(pathLabel("relay")).toContain("релей");
    expect(pathLabel("mixed")).toContain("смешанный");
    expect(pathLabel("unknown")).toContain("ищется");
  });

  it("не падает на незнакомом значении из будущей версии ядра", () => {
    expect(pathLabel("что-то новое")).toContain("ищется");
  });
});

describe("ago", () => {
  const now = 1_700_000_000_000;
  const at = (secondsAgo: number) => now - secondsAgo * 1000;

  it("округляет до человеческих единиц", () => {
    expect(ago(at(0), now)).toBe("только что");
    expect(ago(at(89), now)).toBe("только что");
    expect(ago(at(90), now)).toBe("1 мин назад");
    expect(ago(at(3599), now)).toBe("59 мин назад");
    expect(ago(at(3600), now)).toBe("1 ч назад");
    expect(ago(at(86_399), now)).toBe("23 ч назад");
    expect(ago(at(86_400), now)).toBe("вчера");
    expect(ago(at(86_400 * 3), now)).toBe("3 дн назад");
  });
});

describe("formatUptime", () => {
  it("до часа показывает mm:ss", () => {
    expect(formatUptime(0)).toBe("00:00");
    expect(formatUptime(9)).toBe("00:09");
    expect(formatUptime(605)).toBe("10:05");
    expect(formatUptime(3599)).toBe("59:59");
  });

  it("после часа добавляет часы", () => {
    expect(formatUptime(3600)).toBe("1:00:00");
    expect(formatUptime(3661)).toBe("1:01:01");
    expect(formatUptime(36_000)).toBe("10:00:00");
  });
});

describe("shortId", () => {
  it("режет длинный NodeId и оставляет короткий как есть", () => {
    expect(shortId("abc")).toBe("abc");
    expect(shortId("123456789012")).toBe("123456789012");
    expect(shortId("1234567890123456")).toBe("123456789012…");
  });
});

describe("formatBytes", () => {
  it("форматирует байты от нуля до гигабайт", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(-50)).toBe("0 B");
    expect(formatBytes(Number.NaN)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(Math.round(12.4 * 1024 * 1024))).toBe("12.4 MB");
    expect(formatBytes(Math.round(1.25 * 1024 ** 3))).toBe("1.25 GB");
  });
});

describe("formatSpeed", () => {
  it("форматирует скорость передачи данных", () => {
    expect(formatSpeed(0)).toBe("0 B/s");
    expect(formatSpeed(-10)).toBe("0 B/s");
    expect(formatSpeed(640)).toBe("640 B/s");
    expect(formatSpeed(48 * 1024)).toBe("48 KB/s");
    expect(formatSpeed(Math.round(2.3 * 1024 * 1024))).toBe("2.3 MB/s");
  });
});

describe("formatLoss", () => {
  it("форматирует процент потерь пакетов", () => {
    expect(formatLoss(0)).toBe("0%");
    expect(formatLoss(-1)).toBe("0%");
    expect(formatLoss(0.01)).toBe("0%");
    expect(formatLoss(0.5)).toBe("0.5%");
    expect(formatLoss(3.24)).toBe("3.2%");
    expect(formatLoss(10)).toBe("10%");
    expect(formatLoss(150)).toBe("100%");
  });
});

describe("rttStats", () => {
  it("возвращает null, если нет валидных ненулевых сэмплов", () => {
    expect(rttStats([])).toBeNull();
    expect(rttStats([0, 0, 0])).toBeNull();
    expect(rttStats([-5, Number.NaN, 0])).toBeNull();
  });

  it("считает min/avg/max и jitter=0 для единственного валидного сэмпла", () => {
    expect(rttStats([0, 42, 0])).toEqual({ min: 42, avg: 42, max: 42, jitter: 0 });
  });

  it("игнорирует нули и считает средний модуль разности соседних валидных сэмплов", () => {
    // valid: [20, 30, 26, 40] -> diffs: 10, 4, 14 -> avg diff = 28/3 = 9.33 -> 9
    // avg = (20+30+26+40)/4 = 29
    expect(rttStats([0, 20, 0, 30, 26, 0, 40])).toEqual({
      min: 20,
      avg: 29,
      max: 40,
      jitter: 9,
    });
  });
});

describe("extractInviteToken", () => {
  it("достаёт minehost://join/mh:... и mh:... из сообщений со скобками и кавычками", () => {
    expect(extractInviteToken("minehost://join/mh:endpointabc12345")).toBe(
      "minehost://join/mh:endpointabc12345",
    );
    expect(extractInviteToken('Заходи в мир: <minehost://join/mh:endpoint_xyz-99>!'))
      .toBe("minehost://join/mh:endpoint_xyz-99");
    expect(extractInviteToken('Код: "mh:AbCdEf123456" (держи)')).toBe("mh:AbCdEf123456");
    expect(extractInviteToken("[mh:1234567890ab]")).toBe("mh:1234567890ab");
  });

  it("возвращает null, если кода нет или он слишком короткий", () => {
    expect(extractInviteToken("")).toBeNull();
    expect(extractInviteToken("привет, погнали играть")).toBeNull();
    expect(extractInviteToken("mh:123")).toBeNull();
    expect(extractInviteToken("minehost://join/mh:ab")).toBeNull();
  });
});

describe("formatDiagReport", () => {
  it("формирует краткий отчёт без активных пиров", () => {
    const out = formatDiagReport([], "home", "0.2.0");
    expect(out).toContain("MineHost v0.2.0");
    expect(out).toContain("home");
    expect(out).toContain("Peers: none");
  });

  it("включает сетевой отчёт, пиров, трафик и пути", () => {
    const diag: Diag = {
      peer_id: "abcdef1234567890",
      rtt_ms: 34,
      path: "direct",
      paths: [
        {
          addr: "203.0.113.5:51820",
          relay: false,
          selected: true,
          rtt_ms: 34,
          mtu: 1280,
          cwnd: 32768,
          lost_packets: 1,
        },
      ],
      addrs: ["203.0.113.5:51820"],
      self_addrs: ["198.51.100.2:40000"],
      tx_bytes: 2 * 1024 * 1024,
      rx_bytes: 512 * 1024,
      sent_packets: 1000,
      lost_packets: 5,
      mtu: 1280,
      cwnd: 32768,
      datagrams_tx: 40,
      datagrams_rx: 38,
      net_report: {
        udp_v4: true,
        udp_v6: false,
        symmetric_nat: false,
        preferred_relay: "eu-central",
        relay_latency_ms: 28,
        global_v4: "198.51.100.2:40000",
        global_v6: null,
        captive_portal: false,
      },
    };
    const out = formatDiagReport([diag], "host", "0.3.1");
    expect(out).toContain("MineHost v0.3.1");
    expect(out).toContain("UDP v4=ok v6=no");
    expect(out).toContain("symNAT=no");
    expect(out).toContain("relay=eu-central (28 ms)");
    expect(out).toContain("abcdef123456…");
    expect(out).toContain("rtt 34 ms");
    expect(out).toContain("loss 0.5%");
    expect(out).toContain("*direct 203.0.113.5:51820 (34ms)");
  });
});
