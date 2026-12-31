#!/usr/bin/env bash
# Keeps one open issue with what `nondum check --format github` prints for the current folder.
set -euo pipefail

mark='<!-- nondum shared-remind -->'
title='Markers whose date has passed'
issues="repos/$GITHUB_REPOSITORY/issues"
today=$(date +%F)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
    echo "::error::$1" >&2
    exit 1
}

# Sets $found to the exit code of `nondum check`: 0 without an error, 1 with one.
check() {
    found=0
    nondum check --today "$today" "$@" || found=$?
    [ "$found" -le 1 ] || fail "nondum check could not run (exit code $found)"
}

# A person's issue that quotes our text has another author, and a pull request is no reminder.
our_open_issues() {
    gh api --paginate "$issues?state=open&per_page=100" |
        jq -rs --arg mark "$mark" '
            [.[][]
            | select(.user.login == "github-actions[bot]")
            | select(has("pull_request") | not)
            | select((.body // "") | startswith($mark))
            | .number]
            | sort[]'
}

# send <method> <path> <jq arguments that build the request>
send() {
    local method=$1 path=$2
    shift 2
    jq -n "$@" > "$work/request"
    gh api --method "$method" "$path" --input "$work/request" > "$work/answer"
}

close() {
    send PATCH "$issues/$1" --arg reason "$2" '{state: "closed", state_reason: $reason}'
    echo "Closed issue $1 ($2)"
}

case "$STRICT" in
    true | false) ;;
    *) fail "strict must be true or false, not '$STRICT'" ;;
esac

check --format github > "$work/text"
ours=$(our_open_issues)

if [ -s "$work/text" ]; then
    { echo "$mark" && cat "$work/text"; } > "$work/body"
    if [ -z "$ours" ]; then
        send POST "$issues" --arg title "$title" --rawfile body "$work/body" \
            '{title: $title, body: $body}'
        echo "Opened issue $(jq .number "$work/answer")"
    else
        kept=${ours%%$'\n'*}
        send PATCH "$issues/$kept" --rawfile body "$work/body" '{body: $body}'
        echo "Updated issue $kept"
        for number in ${ours#"$kept"}; do
            close "$number" not_planned
        done
    fi
else
    for number in $ours; do
        close "$number" completed
    done
    echo "Nothing to remind of"
fi

if [ "$STRICT" = true ]; then
    # With the other levels lowered, only an overdue marker is still an error.
    check --no-date info --passed info --form info > "$work/overdue"
    [ "$found" -eq 0 ] || fail "A marker is overdue: see the issue"
fi
