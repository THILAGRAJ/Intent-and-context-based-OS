# Signing keys

`build.postmarketos.org.rsa.pub` is the key postmarketOS signs its packages with, copied
from pmbootstrap (`pmb/data/keys/`). `images/pack.sh` gives apk only the Alpine keys for
the target and this key, so any package not signed by one of them is refused. If
postmarketOS rotates its key, replace this file in a reviewed pull request.
