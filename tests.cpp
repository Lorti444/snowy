// Run the actual parser and simulation without connecting to a compositor.
#define main hyprsnow_main
#include "main.cpp"
#undef main
#undef NDEBUG
#include <cassert>

static void layerTests() {
    Mon monitor;
    monitor.name = "DP-1";
    monitor.w = 1920;
    monitor.h = 1080;
    S.mons = {monitor};
    applyLayers(parseJson(R"({"DP-1":{"levels":{"2":[
        {"namespace":"caelestia-drawers","x":0,"y":0,"w":1920,"h":1080},
        {"namespace":"caelestia-border-exclusion","x":0,"y":540,"w":1,"h":1},
        {"namespace":"waybar","x":0,"y":0,"w":1920,"h":32}],
        "3":[{"namespace":"hyprsnow","w":1920,"h":1080},
             {"namespace":"caelestia-menu","x":50,"y":80,"w":200,"h":100}]}}})"));
    assert(!occludedByLayer(960, 540));
    assert(occludedByLayer(100, 100));
    assert(occludedByLayer(100, 10));
    assert(S.mons.front().topBarH == 32);
    std::istringstream custom("ignore_layers = foo, shell-*, , *, x*y ; comment\n");
    cfg = parseConfig(custom);
    assert(isIgnoredLayerNs("foo") && !isIgnoredLayerNs("foobar"));
    assert(isIgnoredLayerNs("shell-backdrop") && !isIgnoredLayerNs("my-shell-backdrop"));
    assert(!isIgnoredLayerNs("menu") && isIgnoredLayerNs("quickshell"));
    std::istringstream reset("ignore_layers =\n");
    cfg = parseConfig(reset);
    assert(!isIgnoredLayerNs("foo"));
    assert(isIgnoredLayerNs("caelestia-drawers"));
}

static void physicsTests() {
    rng.seed(42);
    Win w;
    applyGeometry(w, 30, 150, 500, 400, false, 0);
    for (int i = 10; i < 50; ++i) deposit(w, i, 1000, 2);
    assert(w.h_[25] == cfg.maxCap);
    applyGeometry(w, 30, 225, 500, 400, true, 0.05);
    assert(!S.ps.empty());
    S.ps.clear();
    deposit(w, 30, 300, 2);
    dropAll(w);
    assert(std::any_of(S.ps.begin(), S.ps.end(), [](const Particle& p) { return p.type == CLUMP; }));
    assert(std::all_of(w.h_.begin(), w.h_.end(), [](float h) { return h == 0; }));
    const auto count = S.ps.size();
    dropAll(w);
    assert(S.ps.size() == count);
}

static void unixSocketTests() {
    char dir[] = "/tmp/snowy-ipc-test.XXXXXX";
    assert(mkdtemp(dir));
    const std::string path = std::string(dir) + "/ipc.sock";
    assert(!unixSocketReachable(""));
    assert(!unixSocketReachable(path));
    {
        std::ofstream file(path);
        assert(file.good());
    }
    assert(!unixSocketReachable(path));
    assert(unlink(path.c_str()) == 0);

    const int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (fd < 0 && (errno == EPERM || errno == EACCES)) {
        puts("Live and stale socket fixture skipped: AF_UNIX denied");
        assert(rmdir(dir) == 0);
        return;
    }
    assert(fd >= 0);
    sockaddr_un addr{};
    addr.sun_family = AF_UNIX;
    memcpy(addr.sun_path, path.c_str(), path.size() + 1);
    assert(bind(fd, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) == 0);
    assert(listen(fd, 1) == 0);
    assert(unixSocketReachable(path));
    close(fd);
    assert(!unixSocketReachable(path)); // Stale socket file still exists.
    assert(unlink(path.c_str()) == 0);
    assert(rmdir(dir) == 0);
}

static void mangoTests() {
    S = Sim{};
    g_mangoTopLayerMons.clear();
    g_mangoWaybarMons.clear();
    g_waybarGeom = WaybarGeom{};
    g_mangoFocusSeq = 0;
    g_mangoPrevFocusedId.clear();

    std::istringstream mcfg("# MangoWC config\nborder_radius = 6\ngap_outer_vertical = 8\n");
    parseMangoConfigStream(mcfg);
    assert(S.rounding == 6.f);
    assert(g_mangoGapOuterV == 8.f);

    applyMangoMonitors(parseJson(R"({"monitors":[
        {"name":"eDP-1","active":true,"x":0,"y":0,"width":1366,"height":768,"scale":1,"transform":"normal","active_tags":[2]},
        {"name":"HDMI-A-1","active":true,"x":1366,"y":0,"width":1080,"height":1920,"scale":1.25,"transform":"90","active_tags":[1]}
    ]})"));
    assert(S.mons.size() == 2);
    assert(S.mons[0].name == "eDP-1" && S.mons[0].w == 1366.f && S.mons[0].h == 768.f && S.mons[0].ws == "2");
    assert(S.mons[1].name == "HDMI-A-1" && S.mons[1].w == 1920.f && S.mons[1].h == 1080.f);

    // Waybar config with JSONC comments
    g_waybarGeom = parseWaybarConfigText(R"({
        // top bar
        "position": "top",
        "height": 30,
        "margin-top": 10,
        "margin-left": 10,
        "margin-right": 10
    })");
    assert(g_waybarGeom.valid && g_waybarGeom.height == 30.f && g_waybarGeom.marginTop == 10.f);

    applyMangoLayers(parseJson(R"({"layers":[
        {"monitor":"eDP-1","layer":"background","name":"wallpaper"},
        {"monitor":"eDP-1","layer":"top","name":"waybar"},
        {"monitor":"eDP-1","layer":"overlay","name":"hyprsnow"}
    ]})"));
    assert(S.layers.size() == 1);
    assert(S.layers[0].x == 10.f && S.layers[0].y == 10.f && S.layers[0].w == 1346.f && S.layers[0].h == 30.f);
    assert(occludedByLayer(600, 20));
    assert(!occludedByLayer(600, 5));
    assert(!occludedByLayer(600, 44));
    assert(g_mangoTopLayerMons.count("eDP-1") == 1);
    assert(g_mangoTopLayerMons.count("HDMI-A-1") == 0);

    cfg = Config{};
    applyMangoClients(parseJson(R"({"clients":[
        {"id":10,"monitor":"eDP-1","is_visible":true,"is_focused":true,"is_fullscreen":false,"is_floating":false,"is_minimized":false,"is_global":false,"is_group":false,"x":8,"y":48,"width":1350,"height":712},
        {"id":11,"monitor":"eDP-1","is_visible":false,"is_focused":false,"is_fullscreen":false,"is_floating":false,"is_minimized":false,"is_global":false,"is_group":false,"x":8,"y":48,"width":1350,"height":712},
        {"id":12,"monitor":"eDP-1","is_visible":true,"is_focused":false,"is_fullscreen":false,"is_floating":true,"is_minimized":false,"is_global":false,"is_group":false,"x":200,"y":120,"width":500,"height":300}
    ]})"));
    assert(S.wins.size() == 3);
    assert(S.ztop.size() == 2);
    assert(S.ztop[0]->addr == "12"); // floating on top
    assert(S.ztop[1]->addr == "10");
    assert(S.mons[0].topBarH == 40.f); // 48 - gap_outer_vertical(8)
    assert(S.mons[0].topMargin == 40.f);
    assert(S.mons[1].topMargin == 0.f);

    // Fullscreen client pauses its monitor
    applyMangoClients(parseJson(R"({"clients":[
        {"id":10,"monitor":"eDP-1","is_visible":true,"is_focused":true,"is_fullscreen":true,"is_floating":false,"is_minimized":false,"is_global":false,"is_group":false,"x":0,"y":0,"width":1366,"height":768}
    ]})"));
    assert(S.mons[0].fullscreen);
    assert(S.ztop.empty());

    // MangoWC client polling keeps tracking floating windows even when watch stream is silent
    assert(shouldPollMangoClients(true, false, 1, 60));
    assert(shouldPollMangoClients(false, true, 2, 60));
    assert(!shouldPollMangoClients(false, true, 1, 60));
    assert(shouldPollMangoClients(false, false, 6, 60));
    assert(!shouldPollMangoClients(false, false, 2, 60));
}

static void modeTests() {
    assert(isValidMode("default"));
    assert(isValidMode("gentle"));
    assert(isValidMode("flurry"));
    assert(isValidMode("blizzard"));
    assert(isValidMode("cozy"));
    assert(isValidMode("arctic"));
    assert(isValidMode("powder"));
    assert(isValidMode("storm") && normalizeMode("storm") == "blizzard");
    assert(isValidMode("holiday") && normalizeMode("holiday") == "cozy");
    assert(!isValidMode("tropical"));
    assert(nextModeName("default") == "gentle");
    assert(nextModeName("powder") == "default");

    std::istringstream blizzardCfg("mode = blizzard\nfps = 30\nmouse = false\n");
    Config c = parseConfig(blizzardCfg);
    assert(c.mode == "blizzard");
    assert(c.wind == 95.f);
    assert(c.drift == 2.2f);
    assert(c.maxParticles == 7500);
    assert(c.accumRate == 0.14f);
    assert(c.fps == 30);
    assert(!c.mouse);
    assert(c.accumulate);

    std::istringstream gentleCfg("mode = gentle\n");
    Config g = parseConfig(gentleCfg);
    assert(g.maxParticles == 1500);

    assert(parsePickedMode("* blizzard   — Strong wind\n") == "blizzard");
    assert(parsePickedMode("  clear      — Drop all snowdrifts\n") == "clear");
    assert(parsePickedMode("  unknown    — nope\n").empty());
    assert(parsePickedMode("").empty());

    std::istringstream customAccum("accum_rate = 0.10\n");
    Config ca = parseConfig(customAccum);
    assert(ca.accumRate == 0.10f);

    std::istringstream powderCfg("mode = powder\n");
    Config p = parseConfig(powderCfg);
    assert(p.mode == "powder");
    assert(!p.accumulate);
    assert(!p.icicles);

    // Runtime mode override preserves hardware/WM options
    applySnowMode(c, "cozy");
    assert(c.mode == "cozy");
    assert(c.fps == 30);
    assert(!c.mouse);
    assert(c.accumulate);
    assert(c.tintWarmth == 0.85f);

    // accumulate = false prevents snow piling up on windows
    cfg = p;
    S.ztop.clear();
    Win w;
    applyGeometry(w, 0, 100, 400, 300, false, 0);
    S.ztop.push_back(&w);
    Particle pt{100, 102, 0, 40, 2, 1, 0, 1, FLAKE, 1, 0, 0, 0};
    assert(!collide(pt, 95));
    assert(std::all_of(w.h_.begin(), w.h_.end(), [](float h) { return h == 0.f; }));
    cfg = Config{};
}

static void pidPathTests() {
    const std::filesystem::path runtime("/run/user/1000");
    const auto expected = pidPathFor(runtime, "wayland-0");
    assert(pidPathFor(runtime, "") == expected);
    assert(pidPathFor(runtime, "/run/user/1000/./wayland-0") == expected);
    assert(pidPathFor(runtime, "wayland-1") != expected);
}

int main() {
    pidPathTests();
    unixSocketTests();
    layerTests();
    physicsTests();
    mangoTests();
    modeTests();
    puts("Socket, MangoWC, modes, layer, config and snow physics tests passed");
}
