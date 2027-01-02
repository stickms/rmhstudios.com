# shellcheck shell=bash
# What the host and each container use of their memory, for the log and the release journal. The limits in
# docker-compose.yml are sized from these numbers.

# One line for the host and one per container of this project, in MB, into the file the step timings collect in
# (release-state.mjs recordSteps reads both). Taken before the pull: these containers have served since the last deploy,
# so `peak` covers a whole release. `anon` is what the kernel cannot drop; `used` and `peak` also count file cache.
# A kernel without memory.peak (before 5.19) gives `-`.
record_host_memory() {
    local meminfo="${DEPLOY_MEMINFO:-/proc/meminfo}" cgroups="${DEPLOY_CGROUP_ROOT:-/sys/fs/cgroup}"
    local host ids name id limit dir used peak anon total=0
    host=$(awk '/^MemTotal:/ {t=$2} /^MemAvailable:/ {a=$2} /^SwapTotal:/ {s=$2} /^SwapFree:/ {f=$2}
        END {printf "%d %d %d %d", t/1024, a/1024, s/1024, (s-f)/1024}' "$meminfo" 2>/dev/null) || return 0
    memory_line host "$host"
    ids=$(timeout 10 "$DOCKER_BIN" ps -q --filter "label=com.docker.compose.project=${PROJECT_NAME}" 2>/dev/null) || ids=""
    if [ -n "$ids" ]; then
        while read -r name id limit; do
            [[ "$limit" =~ ^[0-9]+$ ]] || continue
            dir="$cgroups/system.slice/docker-${id}.scope"
            [ -d "$dir" ] || dir="$cgroups/docker/$id"
            used=$(cat "$dir/memory.current" 2>/dev/null) || used=""
            peak=$(cat "$dir/memory.peak" 2>/dev/null) || peak=""
            anon=$(awk '$1 == "anon" {print $2}' "$dir/memory.stat" 2>/dev/null) || anon=""
            total=$((total + limit))
            memory_line "${name#/}" "$(to_mb "$limit") $(to_mb "$used") $(to_mb "$anon") $(to_mb "$peak")"
        done < <(xargs timeout 10 "$DOCKER_BIN" inspect -f '{{.Name}} {{.Id}} {{.HostConfig.Memory}}' <<< "$ids" 2>/dev/null)
    fi
    # shellcheck disable=SC2086
    set -- $host
    log "Host memory: ${1} MB, ${2} MB available, ${4} of ${3} MB swap used; the running containers' limits add up to $(to_mb "$total") MB."
}

memory_line() {
    [ -z "$STEP_DEFER_FILE" ] || printf 'memory %s %s\n' "$1" "$2" >> "$STEP_DEFER_FILE" 2>/dev/null || true
}

to_mb() {
    if [[ "$1" =~ ^[0-9]+$ ]]; then echo $(( $1 / 1048576 )); else echo -; fi
}
