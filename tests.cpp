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

int main() {
    layerTests();
    physicsTests();
    puts("Layer, config and snow physics tests passed");
}
