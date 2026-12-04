#!/usr/bin/env bash
# Sourced by deploy.sh — keep the Demucs (htdemucs) ONNX model on the VPS, for the in-browser stem separation in
# RMH Music. The browser fetches it from /vendor/demucs/<file> on our own origin (the CSP allows no other host);
# Apache serves that directory (deploy/apache/rmhstudios.conf). The model is NOT in git or in the image: 180 MB that
# only changes when the pin below does.
#
#   ensure_demucs_model     0 always. Logs what it did: already there, downloaded, or why it could not (a
#                           missing model only turns the feature off in the browser; it never fails a deploy).
#
# The file is pinned by Hugging Face commit and checked against a sha256 (and its size) before it is moved into
# place, so a changed or tampered upstream file is never served. The served name carries the checksum prefix, so
# Apache can cache it as immutable and a new pin is a new URL.
#
# Pin: https://huggingface.co/timcsy/demucs-web-onnx (htdemucs_embedded.onnx: facebookresearch/demucs v4
# "htdemucs", the STFT stays outside the graph: inputs `input` [1,2,343980] and `x` [1,4,2048,336], 44.1 kHz).
# Upstream Demucs is MIT; that conversion's repository declares no licence of its own.
# Moving the pin is a deliberate edit of the four values below (and of the browser's matching constants).
#
# Env: DEMUCS_MODEL_DIR (default /home/rmhstudios/models/demucs: under the deploy user's home, which the webhook
#      sandbox may write) · DEMUCS_MODEL_URL, DEMUCS_MODEL_SHA256, DEMUCS_MODEL_BYTES (overrides, for tests) ·
#      CURL_BIN · log() from deploy.sh

DEMUCS_MODEL_REV="92e33df61cfc9eb820272aaa62d2ef6dcf4d950d"
DEMUCS_MODEL_SHA256_PIN="e5e425c17683f163a472462eb5f5a4ffcd11c31858d57fbd0833b012d8b88077"
DEMUCS_MODEL_BYTES_PIN=180534758
DEMUCS_MODEL_URL_PIN="https://huggingface.co/timcsy/demucs-web-onnx/resolve/${DEMUCS_MODEL_REV}/htdemucs_embedded.onnx"

# The file name Apache serves and the browser asks for: the checksum prefix is part of it.
demucs_model_file() {
    printf 'htdemucs.%s.onnx' "$(printf '%s' "${DEMUCS_MODEL_SHA256:-$DEMUCS_MODEL_SHA256_PIN}" | cut -c1-12)"
}

ensure_demucs_model() {
    local dir sha bytes url file final part have free_kb need_kb
    dir="${DEMUCS_MODEL_DIR:-/home/rmhstudios/models/demucs}"
    sha="${DEMUCS_MODEL_SHA256:-$DEMUCS_MODEL_SHA256_PIN}"
    bytes="${DEMUCS_MODEL_BYTES:-$DEMUCS_MODEL_BYTES_PIN}"
    url="${DEMUCS_MODEL_URL:-$DEMUCS_MODEL_URL_PIN}"
    file=$(demucs_model_file)
    final="$dir/$file"
    part="$final.part"

    if ! mkdir -p "$dir" 2>/dev/null; then
        log "WARNING: cannot create $dir; the Demucs model is not installed (stem separation stays off)."
        return 0
    fi
    chmod 755 "$dir" 2>/dev/null || true

    have=$(stat -c %s "$final" 2>/dev/null || echo 0)
    if [ "$have" = "$bytes" ]; then
        log "Demucs model already installed ($file)."
        return 0
    fi

    # Twice the file: the partial download and the finished one are never both needed, but a full disk is
    # the one failure worth refusing early instead of filling the host.
    free_kb=$(df -Pk "$dir" 2>/dev/null | awk 'NR==2 {print $4}')
    need_kb=$(( bytes / 1024 * 2 ))
    if [ -n "$free_kb" ] && [ "$free_kb" -lt "$need_kb" ]; then
        log "WARNING: only $(( free_kb / 1024 )) MB free under $dir; the Demucs model needs about $(( need_kb / 1024 )) MB. Not downloading."
        return 0
    fi

    log "Downloading the Demucs model ($(( bytes / 1024 / 1024 )) MB, pinned ${DEMUCS_MODEL_REV:0:8})..."
    rm -f "$part"
    if ! "${CURL_BIN:-curl}" -fsSL --retry 3 --retry-delay 5 --connect-timeout 20 --max-time 900 -o "$part" "$url" 2>/dev/null; then
        log "WARNING: the Demucs model download failed; the site deploy is unaffected. It is retried on the next deploy."
        rm -f "$part"
        return 0
    fi
    if [ "$(stat -c %s "$part" 2>/dev/null || echo 0)" != "$bytes" ] \
        || [ "$(sha256sum "$part" 2>/dev/null | cut -d' ' -f1)" != "$sha" ]; then
        log "WARNING: the downloaded Demucs model failed its size or sha256 check; it was discarded and nothing is served."
        rm -f "$part"
        return 0
    fi
    chmod 644 "$part" 2>/dev/null || true
    mv -f "$part" "$final"

    # An older pin's file is dead weight once the new one is in place.
    local old
    for old in "$dir"/htdemucs.*.onnx; do
        [ -e "$old" ] && [ "$old" != "$final" ] && rm -f "$old"
    done
    log "Demucs model installed ($file)."
    return 0
}
