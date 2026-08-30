#!/usr/bin/env bash
set -e

echo "🚀 Building NebulaSync WebAssembly Frontend..."

# Ensure wasm target is installed
rustup target add wasm32-unknown-unknown || true

# Ensure trunk is installed
if ! command -v trunk &> /dev/null; then
    echo "📦 Installing trunk..."
    TRUNK_VERSION="v0.21.14"
    # Download trunk binary for Linux (Vercel CI runner)
    if [[ "$OSTYPE" == "linux-gnu"* ]]; then
        curl -L --proto '=https' --tlsv1.2 -sSf "https://github.com/trunk-rs/trunk/releases/download/${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" | tar -xzf- -C /usr/local/bin 2>/dev/null || cargo install trunk --locked
    else
        cargo install trunk --locked
    fi
fi

# Build release bundle
cd web
trunk build --release

echo "✅ WebAssembly build complete! Output located at web/dist/"
