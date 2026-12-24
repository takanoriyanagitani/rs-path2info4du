iwasi=./path2info4du.wasm
out="./opt.wasm"

wasm-opt \
	-O4 \
	-o "${out}" \
	--enable-simd \
	--enable-relaxed-simd \
	--enable-bulk-memory \
	--enable-nontrapping-float-to-int \
	--enable-multivalue \
	--enable-tail-call \
	--inline-functions-with-loops \
	--flatten \
	--rereloop \
	"${iwasi}"
