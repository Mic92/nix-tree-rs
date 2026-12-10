# Render with: ./docs/render-demo.sh

Output docs/demo.webp

Require nix-tree

Set Shell "bash"
Set FontSize 14
Set Width 1200
Set Height 720
Set Padding 12
Set Theme "Catppuccin Mocha"
Set TypingSpeed 40ms
Set PlaybackSpeed 1.0

Type "nix-tree ~/.nix-profile"
Sleep 500ms
Enter
# Skip closure load time.
Hide
Sleep 5s
Show
Sleep 1.5s

# user-environment -> home-manager-path -> packages
Right
Sleep 800ms
Down
Sleep 600ms
Right
Sleep 1s
Down@120ms 8
Sleep 800ms

# Into one package's dependencies and back again.
Right
Sleep 800ms
Down@150ms 3
Sleep 800ms
Left
Sleep 800ms

# Sort by what each package adds on its own.
Type "s"
Sleep 2s

# Search across the whole closure.
Type "/"
Sleep 400ms
Type "openssl"
Sleep 1s
Enter
Sleep 1.5s

# Why is it here? Jump to one of the chains.
Type "w"
Sleep 2s
Down@300ms 2
Sleep 800ms
Enter
Sleep 1.5s

# Copy the store path.
Type "y"
Sleep 1.5s

Type "?"
Sleep 3.5s
Escape
Sleep 800ms

Type "q"
Sleep 500ms
