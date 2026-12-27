//! Recompilador: lee los opcodes que graba la extension y genera C, una funcion nativa por funcion PHP.
mod emite;
mod lee;
mod rapido;
mod registros;
use std::{collections::{BTreeMap, HashMap}, fs, path::PathBuf};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 { eprintln!("uso: recomp <volcado> <zend_vm_opcodes.h> <carpeta de salida> [--cuenta] [--usa perfil --repite n] [--solo lista]"); std::process::exit(2) }
    let nombres = lee::opcodes(&a[2]);
    let mut fns = lee::volcado(&a[1]);
    let valor = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1).cloned());
    // Con --usa se recompilan solo las funciones que mas trabajan segun un perfil real: «id entradas instrucciones».
    let ident = |f: &lee::Fun| format!("{:016x}", f.h1 ^ f.h2.rotate_left(17));
    let mut calor: HashMap<String, f64> = HashMap::new();
    if let Some(p) = valor("--usa") {
        let min: f64 = valor("--repite").map_or(3.0, |x| x.parse().unwrap()); let seg: f64 = valor("--seguidas").map_or(0.0, |x| x.parse().unwrap());
        // Perfil «id entradas instrucciones [...]»; la linea «rt» de los contadores fieles no es una funcion.
        for l in fs::read_to_string(p).unwrap().lines() { let v: Vec<&str> = l.split(' ').collect(); if v[0] == "rt" { continue } if v[2].parse::<f64>().unwrap() / v[1].parse::<f64>().unwrap() < seg { continue } let e = calor.entry(v[0].into()).or_insert(0.0); *e = e.max(v[2].parse().unwrap()); }
        for f in &fns { if let Some(x) = calor.get_mut(&ident(f)) { *x /= f.ops.len() as f64; } }
        fns.retain(|f| calor.get(&ident(f)).map_or(false, |x| *x >= min));
    }
    // Con --solo se recompilan solo las funciones de una lista «nombre<tab>archivo:linea[...]», la que da detector/informe.php --candidatas.
    if let Some(p) = valor("--solo") {
        let lista: std::collections::HashSet<String> = fs::read_to_string(p).unwrap().lines().filter_map(|l| l.split('\t').nth(1).map(Into::into)).collect();
        fns.retain(|f| lista.contains(&f.sitio));
        if fns.is_empty() { eprintln!("ninguna funcion de la lista esta en el volcado"); std::process::exit(1) }
    }
    let sal = PathBuf::from(&a[3]);
    let cuenta = a.iter().any(|x| x == "--cuenta");
    let lento = a.iter().any(|x| x == "--sin-rapidos");
    let _ = fs::remove_dir_all(&sal);
    fs::create_dir_all(&sal).unwrap();
    let mut man: BTreeMap<u32, u32> = BTreeMap::new();
    for f in &fns { for o in &f.ops { man.insert(o.man, 0); } }
    // El indice de Zend se usa tal cual: asi el C de una funcion no cambia al anadir otras y se puede reutilizar lo compilado.
    for (k, v) in man.iter_mut() { *v = *k }
    let n_man = man.keys().max().map_or(1, |m| *m as usize + 1);

    let mut tabla = String::new(); let mut ops = 0usize; let mut trozos: BTreeMap<u64, String> = BTreeMap::new(); let bits = { let mut b = 0; while (fns.iter().map(|f| f.ops.len()).sum::<usize>() >> b) > 4000 { b += 1 } b };
    let trozo_n: usize = valor("--trozo").map_or(60, |x| x.parse().unwrap());
    // Las mas usadas, juntas y primero.
    let mut orden: Vec<usize> = (0..fns.len()).collect();
    if !calor.is_empty() { orden.sort_by(|a, b| calor[&ident(&fns[*b])].total_cmp(&calor[&ident(&fns[*a])])); }
    // Con --solo (las funciones que senala el detector) o con --registros, los bucles van ademas en registros; en una biblioteca grande el codigo de mas costaria mas de lo que ahorra.
    let mut emisores: Vec<emite::Emisor> = fns.iter().enumerate().map(|(i, f)| emite::Emisor::nuevo(f, i, &nombres, &man, cuenta, lento)).collect();
    let solo_bucles = a.iter().any(|x| x == "--solo-bucles"); if solo_bucles && (lento || cuenta) { eprintln!("--solo-bucles no va con --cuenta ni con --sin-rapidos"); std::process::exit(2) }
    let reg = !lento && !cuenta && !a.iter().any(|x| x == "--sin-registros") && (solo_bucles || valor("--solo").is_some() || a.iter().any(|x| x == "--registros" || x == "--solo-registros"));
    let (puras, cod_puras) = if reg { registros::puras(&emisores) } else { Default::default() };
    // En ese caso, lo que tiene bucles y no puede ir en registros no se convierte: el codigo generico no es mas rapido que PHP y a veces es mas lento. `--todas` lo convierte igual; `--solo-registros` deja ademas en PHP lo que no tiene bucles ni cuentas.
    let estricto = solo_bucles || a.iter().any(|x| x == "--solo-registros"); let filtra = reg && !a.iter().any(|x| x == "--todas"); let mut dentro = vec![true; fns.len()]; let de_puras: std::collections::HashSet<&str> = puras.values().map(|p| p.id.trim_end_matches('x')).collect();
    // Con --solo-bucles se entra por los bucles, no por la funcion. Las puras no cambian: otras las llaman como funciones de C y se reconocen por su primera instruccion.
    if solo_bucles { for e in emisores.iter_mut() { if !de_puras.contains(e.id.as_str()) { e.limita(); if reg { if let Some(v) = registros::escoge(e, &puras) { e.solo(&v) } } } } }
    for (k, i) in orden.into_iter().enumerate() { let f = &fns[i];
        let r = emisores[i].emite(if reg { Some(&puras) } else { None }); if filtra && !r.con_registros && (estricto || r.tiene_bucles) && !de_puras.contains(emisores[i].id.as_str()) { dentro[i] = false; continue }
        trozos.entry(if !calor.is_empty() { (k / trozo_n) as u64 } else if bits == 0 { 0 } else { f.h1 >> (64 - bits) }).or_default().push_str(&r.codigo); tabla.push_str(&r.tabla); ops += f.ops.len();
    }
    if ops == 0 { eprintln!("ninguna de las {} funciones tiene bucles o calculos que convenga convertir", fns.len()); std::process::exit(1) }
    let quedan: Vec<&_> = fns.iter().zip(&dentro).filter(|x| *x.1).map(|x| x.0).collect(); let n_fns = quedan.len();
    for (k, v) in &trozos { fs::write(sal.join(format!("t{k:05}.c")), format!("#include \"rt.h\"\n{cod_puras}{v}")).unwrap() }
    let trozo = trozos.len();
    let mut t = String::from("#include \"nativo.h\"\n#include <stddef.h>\n#include \"php_version.h\"\n");
    t.push_str(&tabla);
    t.push_str("static const nativo_fn fns[] = {\n");
    for (i, f) in quedan.iter().enumerate() { t.push_str(&{ let id = format!("{:016x}", f.h1 ^ f.h2.rotate_left(17)); format!("{{0x{:016x}ull,0x{:016x}ull,E{id},D{id},sizeof(E{id})/4,{i}}},\n", f.h1, f.h2) }) }
    t.push_str("};\n__attribute__((visibility(\"hidden\"))) void *MAN[");
    t.push_str(&format!("{}];\n__attribute__((visibility(\"hidden\"))) uint64_t PERF[8192];\nuint64_t *nativo_perf = PERF;\nstatic const uint32_t mi[] = {{{}}};\n", n_man, (0..n_man as u32).map(|k| k.to_string()).collect::<Vec<_>>().join(",")));
    t.push_str(&format!("__attribute__((visibility(\"hidden\"))) uint64_t CUENTA[{}];\nuint64_t nativo_cuenta_rt[4];\n", if cuenta { fns.len() * 8 } else { 1 }));
    t.push_str(&format!("nativo_lib nativo_biblioteca = {{ NATIVO_ABI, {}, {}, fns, mi, MAN, {}, PHP_VERSION }};\n", n_fns, n_man, if cuenta { "CUENTA" } else { "NULL" }));
    t.push_str("extern char __start_puertas[], __stop_puertas[];\nvoid *nativo_limites[2] = { __start_puertas, __stop_puertas };\n");
    // El juicio de los bucles, en paginas propias: la extension las comparte entre todos los procesos (rt.h). Este archivo se enlaza el ultimo, asi que su bloque cierra la seccion.
    if solo_bucles { t.push_str("extern char __start_juicio[], __stop_juicio[];\nstatic char fin_juicio[4096] __attribute__((used, section(\"juicio\"), aligned(4096)));\nvoid *nativo_juicio[2] = { __start_juicio, __stop_juicio };\n"); }
    fs::write(sal.join("tabla.c"), t).unwrap();
    fs::write(sal.join("nombres.txt"), quedan.iter().enumerate().map(|(i, f)| format!("{i} {} {}\n", f.nombre, f.sitio)).collect::<String>()).unwrap();
    let mut mn: BTreeMap<u32, String> = BTreeMap::new();
    for f in &fns { for o in &f.ops { mn.entry(o.man).or_insert_with(|| format!("{} {} {}", nombres.nom.get(&o.cod).cloned().unwrap_or_default(), o.t1, o.t2)); } }
    fs::write(sal.join("manejadores.txt"), mn.iter().map(|(k, v)| format!("{k} {v}\n")).collect::<String>()).unwrap();
    eprintln!("{} funciones, {} instrucciones, {} archivos C{}", n_fns, ops, trozo, if n_fns < fns.len() { format!("; {} se quedan en PHP", fns.len() - n_fns) } else { String::new() });
}
