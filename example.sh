#!/bin/zsh

wsm="./path2info4du.wasm"

run_wasi() {
	cat /dev/stdin |
		wazero \
			run \
			-mount "$PWD:.:ro" \
			"${wsm}"
}

input1() {
	ls
}

input2() {
	echo NOENT
	echo README
	echo Cargo.toml
}

parse() {
	deno eval '
    const buf = new Uint8Array(16);
    const view = new DataView(buf.buffer);
    const cnt = Deno.stdin.readSync(buf);
    if(16 !== cnt) throw new Error("partial read");

    const ftyp = view.getUint32(0, true);
    const len = view.getFloat32(4, true);
    const mdos = view.getUint32(8, true);

    const dec = new TextDecoder();
    const decoded = dec.decode(buf.subarray(12));

    const ftyp2str = [
      "unknown",
      "block",
      "char",
      "dir",
      "regular",
      "dgram",
      "stream",
      "link",
    ];

    const dymd = mdos >> 16;
    const dhms = mdos & 0xffff;

    const y7 = dymd >> 9;
    const m4 = (dymd >> 5) & 0x0f;
    const d5 = dymd & 0x1f;
    const ymd = [y7 + 1980, m4, d5];

    const h5 = dhms >> 11;
    const m6 = (dhms >> 5) & 0x3f;
    const s5 = dhms & 0x1f;

    const hms = [h5, m6, s5<<1];

    console.info({
      file_type: ftyp2str[ftyp] ?? "unknown",
      len,
      ymd,
      hms,
      ext_4b: decoded,
    });
  '
}

echo input 1
input1 | run_wasi | xxd
echo

echo input 2
input2 | run_wasi | xxd
echo

echo link, parsed
ls "${wsm}" | run_wasi | parse
echo

echo toml, parsed
ls ./Cargo.toml | run_wasi | parse
echo

echo toml, stat
stat -x ./Cargo.toml
echo
