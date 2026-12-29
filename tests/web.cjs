// Run after packaging, with Playwright and a host-native validation core in target/debug.
const { chromium } = require("playwright"),
  assert = require("node:assert/strict");
const path = require("path"),
  fs = require("fs"),
  cp = require("child_process");
(async () => {
  const home = fs.mkdtempSync(path.resolve("cache/ui-test-"));
  const manager = path.resolve("target/debug/easytier-manager");
  const child = cp.spawn(manager, ["serve"], { cwd: home, stdio: "inherit" });
  let browser;
  try {
    cp.execFileSync("unzip", [
      "-oq",
      path.resolve("dist/EasyTier-Magisk-Module-" + require("../package.json").version + "-arm64.zip"),
      "webroot/*",
      "-d",
      home,
    ]);
    browser = await chromium.launch({
      executablePath:
        process.env.CHROME ||
        (process.platform === "darwin" ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : undefined),
      args: ["--disable-background-networking"],
    });
    const p = await browser.newPage({
      viewport: { width: 390, height: 844 },
      offline: true,
    });
    p.setDefaultTimeout(3000);
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    await p.exposeFunction("nativeCall", (command) => {
      const m = command.match(
        /^\/data\/adb\/modules\/easytier_mobile\/bin\/easytier-manager call ([a-zA-Z0-9+/=]+)$/,
      );
      assert(m);
      const data = JSON.parse(Buffer.from(m[1], "base64"));
      assert(
        ["list", "save", "delete", "import", "export", "wireguard"].includes(
          data.op,
        ),
      );
      const res = cp.execFileSync(manager, ["call", m[1]], {
        cwd: home,
        encoding: "utf8",
      });
      if (!["export", "import"].includes(data.op))
        assert(!res.includes("demo-pass") && !res.includes("demo-server"));
      return res;
    });
    await p.addInitScript(() => {
      window.ksu = {
        exec(c, o, k) {
          window
            .nativeCall(c)
            .then((out) => window[k](0, out, ""))
            .catch((e) => window[k](1, "", ""));
        },
      };
    });
    await p.goto(
      require("url").pathToFileURL(path.join(home, "webroot/index.html")).href,
    );
    const txt = (s) => p.getByText(s, { exact: true }).first();
    const click = (s) => txt(s).click();
    const shot = async (name) => {
      await p.waitForTimeout(100);
      assert(
        await p.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
      await p.screenshot({ path: "dist/previews/" + name + ".png" });
    };
    p.on("console", (m) => {
      if (m.type() === "error") console.log(m.text().slice(0, 80));
    });
    async function open(s) {
      await p.locator(".jump").filter({ hasText: s }).first().click();
      await txt("完成").waitFor();
    }
    async function done() {
      await click("完成");
      await p.waitForTimeout(100);
    }
    async function save() {
      await click("保存配置");
      await p.waitForTimeout(350);
      if (await p.getByRole("alert").count())
        throw Error(await p.getByRole("alert").innerText());
    }
    const product = "EasyTier Magisk Module";
    assert.equal(await p.title(), product);
    await p.getByText(product, { exact: true }).waitFor();
    await click("运行记录");
    await p.getByText(product + " " + require("../package.json").version, { exact: false }).waitFor();
    await click("概览");
    await click("新建配置");
    await open("TOML 配置");
    await p
      .locator("textarea")
      .fill(fs.readFileSync("tests/desktop.toml", "utf8"));
    await click("导入到草稿");
    await txt("家庭内网").waitFor();
    await open("省电策略");
    const smart = p.getByRole("radio", { name: /智能省电/ });
    assert(await smart.isChecked());
    assert.equal(await p.getByLabel("低电量暂停").inputValue(), "15");
    await p.getByText("日常在线").first().click();
    assert(!(await smart.isChecked()));
    await smart.check();
    await click("开机自动连接");
    await p.getByLabel("低电量暂停").selectOption("15");
    await done();
    await save();
    await txt("家庭内网").waitFor();
    await click("编辑");
    await shot("editor");
    await p.evaluate(() => scrollTo(0, document.body.scrollHeight));
    await shot("services");
    for (const [t, key] of [
      ["Magic DNS", "dns"],
      ["访问控制 ACL", "acl"],
      ["WireGuard 门户", "portal"],
      ["省电策略", "power"],
      ["代理与端口转发", "forward"],
      ["协议与打洞", "punch"],
      ["传输与纠错", "fec"],
      ["子网与路由", "routes"],
      ["网卡与性能", "nic"],
      ["出口节点", "exit"],
      ["节点与监听", "nodes"],
      ["中转策略", "relay"],
    ]) {
      await open(t);
      await shot(key);
      if (key === "portal") {
        await click("导出 .conf");
        await p.getByPlaceholder("vpn.example:51820").fill("vpn.example:51820");
        await click("确认导出");
        const cfg = await p.locator(".code").inputValue();
        assert(
          cfg.includes("Address = 10.42.0.21/32") &&
            cfg.includes("Endpoint = vpn.example:51820"),
        );
        await click("关闭");
      }
      if (key === "acl") {
        await p
          .locator(".subhead")
          .last()
          .evaluate((e) => e.scrollIntoView());
        await p.evaluate(() => scrollBy(0, -80));
        await shot("rule");
      }
      await done();
    }
    await open("TOML 配置");
    await click("导出 TOML");
    await click("确认导出");
    const exported = await p.locator(".code").inputValue();
    assert(
      exported.includes("demo-pass-group") &&
        exported.includes("demo-pass-network") &&
        exported.includes("wireguard_private_key"),
    );
    await click("关闭");
    await done();
    await open("DERP 与安全模式");
    await p.locator("textarea").fill(
      JSON.stringify({
        Regions: {
          1: {
            RegionID: 1,
            Nodes: [
              { RegionID: 1, HostName: "relay.example" },
              { RegionID: 1, HostName: "edge.example" },
            ],
          },
        },
      }),
    );
    await click("合并到初始节点");
    await done();
    await open("基础配置");
    await p.getByPlaceholder("例如 家庭网络").fill("家庭网");
    await done();
    await save();
    const db = JSON.parse(fs.readFileSync(path.join(home, "profiles.json")))[0];
    assert(
      db.peers.split("\n").length === 3 &&
        db.secret === "demo-pass-network-2026" &&
        db.boot &&
        db.mode === "smart" &&
        db.battery === 15,
    );
    assert(
      exported.includes(db.advanced.portal.wireguard_private_key) &&
        db.advanced.acl.group.declares[0].group_secret === "demo-pass-group",
    );
    await click("＋ 新建网络");
    await click("远程下发");
    await open("基础配置");
    await p.getByPlaceholder("例如 家庭网络").fill("远程办公");
    await p
      .locator("input[type=password]")
      .fill("udp://demo-server.example:22020/group");
    await done();
    await save();
    await txt("远程办公").waitFor();
    const remote = JSON.parse(
      fs.readFileSync(path.join(home, "profiles.json")),
    )[1];
    assert(remote.mode === "smart" && remote.battery === 15 && !remote.boot);
    await shot("networks");
    await click("编辑");
    for (const width of [320, 430, 700]) {
      await p.setViewportSize({ width, height: 844 });
      await p.emulateMedia({ colorScheme: width === 430 ? "dark" : "light" });
      await shot("width" + width);
      for (const t of [
        "Magic DNS",
        "访问控制 ACL",
        "省电策略",
        "WireGuard 门户",
        "协议与打洞",
      ]) {
        await open(t);
        assert(
          await p.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        );
        await done();
      }
    }
    await p.getByLabel("返回").click();
    await click("删除");
    await click("确认删除");
    await txt("家庭网").waitFor({ state: "hidden" });
    assert.deepEqual(errors, []);
    console.log(
      "WebUI: typed import, all tabs, WG/TOML, DERP, masked edit + policy, remote profile, layouts, delete OK",
    );
  } finally {
    if (browser) await browser.close();
    if (child.exitCode === null)
      cp.execFileSync(manager, ["shutdown"], { cwd: home });
  }
})();
