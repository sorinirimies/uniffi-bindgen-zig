#!/usr/bin/env nu
# Push the default branch and the tags to the read-only Codeberg mirror.
# Env: CODEBERG_TOKEN (without it nothing is mirrored), CODEBERG_USER, BRANCH, GITHUB_REPOSITORY.
def main [] {
    let token = ($env.CODEBERG_TOKEN? | default "")
    if ($token | is-empty) {
        print "::notice::CODEBERG_TOKEN is not set: nothing mirrored"
        return
    }
    let basic = ($"($env.CODEBERG_USER):($token)" | encode base64)
    print $"::add-mask::($basic)"
    let branch = $env.BRANCH
    ^git -c $"http.extraheader=Authorization: Basic ($basic)" push $"https://codeberg.org/($env.GITHUB_REPOSITORY).git" $"refs/remotes/origin/($branch):refs/heads/($branch)" --tags
}
