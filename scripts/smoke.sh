#!/bin/sh
# Runs the Java bridge against the real Rust library (Linux, no Minecraft needed)
# and writes menu previews to target/preview/.
set -eu
cd "$(dirname "$0")/.."
cargo build --release -p rusting-core
out=target/smoke
rm -rf "$out"
mkdir -p "$out/cls" "$out/res/natives/linux-x86_64" target/preview
cp target/release/librusting_core.so "$out/res/natives/linux-x86_64/"
javac -d "$out/cls" java/common/src/main/java/dev/rusting/*.java java/common/src/main/java/dev/rusting/p2p/*.java java/dev-test/*.java
java -Djava.awt.headless=true -cp "$out/cls:$out/res" Smoke target/preview
java -Djava.awt.headless=true -cp "$out/cls" ShareTest
java -cp "$out/cls" P2pTest
