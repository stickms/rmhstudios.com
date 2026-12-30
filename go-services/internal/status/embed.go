package status

import (
	"crypto/sha256"
	_ "embed"
	"encoding/hex"
	"net/http"
	"strconv"
)

// The page's one font file, embedded in the binary and served from the page's
// own origin at a content-addressed path, so the status page still loads
// nothing from anywhere else. Recipe: scripts/status-font.sh. Licence and
// provenance: assets/CREDITS.md.
//
//go:embed assets/rcb-latin.woff2
var rcbFont []byte

var (
	rcbPath  = "/_/rcb-" + shortHash(rcbFont) + ".woff2"
	rcbFile  = rcbPath[len("/_/"):]
	rcbETag  = `"` + shortHash(rcbFont) + `"`
	rcbFace  = fontFaceCSS()
	assetMap = map[string]staticAsset{}

	// The page's script is a file of its own, not inline: the live page asks for
	// itself every half minute and need not carry the script each time.
	pageJSPath = "/_/page-" + shortHash([]byte(pageJS)) + ".js"
)

type staticAsset struct {
	body []byte
	typ  string
	etag string
}

func init() {
	assetMap[rcbFile] = staticAsset{body: rcbFont, typ: "font/woff2", etag: rcbETag}
	assetMap[pageJSPath[len("/_/"):]] = staticAsset{body: []byte(pageJS), typ: "text/javascript; charset=utf-8", etag: `"` + shortHash([]byte(pageJS)) + `"`}
}

func shortHash(b []byte) string {
	h := sha256.Sum256(b)
	return hex.EncodeToString(h[:])[:10]
}

// fontFaceCSS declares the face and its metric-matched fallback, so the swap
// moves nothing and a failed font load leaves the page in system type.
func fontFaceCSS() string {
	return `@font-face{font-family:"Radio Canada Big";src:url(` + rcbPath + `) format("woff2");font-weight:400 700;font-style:normal;font-display:swap}` +
		`@font-face{font-family:"RCB fallback";src:local("Arial"),local("Helvetica Neue"),local("Segoe UI");size-adjust:97%;ascent-override:93%;descent-override:24%}` + "\n"
}

// handleStatic serves the content-addressed files under /_/.
func (d *dashboard) handleStatic(w http.ResponseWriter, r *http.Request) {
	a, ok := assetMap[r.PathValue("file")]
	if !ok {
		http.NotFound(w, r)
		return
	}
	h := w.Header()
	h.Set("Content-Type", a.typ)
	h.Set("Cache-Control", "public, max-age=31536000, immutable")
	h.Set("ETag", a.etag)
	h.Set("Content-Length", strconv.Itoa(len(a.body)))
	if r.Header.Get("If-None-Match") == a.etag {
		w.WriteHeader(http.StatusNotModified)
		return
	}
	_, _ = w.Write(a.body)
}
