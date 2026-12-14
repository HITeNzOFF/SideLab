use crate::*;
use zbus::{
    blocking::{Proxy, connection::Builder},
    zvariant::OwnedObjectPath,
};
type Node = (String, OwnedObjectPath);
pub fn tree(pid: u32, title: &str) -> Result<Value> {
    let addr = format!("unix:path=/run/user/{}/lab-a11y", unsafe { libc::getuid() });
    let c = Builder::address(addr.as_str())?
        .method_timeout(Duration::from_secs(3))
        .build()?;
    let bus = Proxy::new(
        &c,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    let iface = "org.a11y.atspi.Accessible";
    let registry = Proxy::new(
        &c,
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/accessible/root",
        iface,
    )?;
    let children = |p: &Proxy| p.call::<_, _, Vec<Node>>("GetChildren", &());
    let mut roots = vec![];
    for (sender, path) in children(&registry)? {
        if bus.call::<_, _, u32>("GetConnectionUnixProcessID", &(sender.as_str(),))? != pid {
            continue;
        }
        let p = Proxy::new(&c, sender.as_str(), path.as_str(), iface)?;
        for (s, t) in children(&p)? {
            if sender == s
                && Proxy::new(&c, s.as_str(), t.as_str(), iface)?.get_property::<String>("Name")?
                    == title
            {
                roots.push((s, t))
            }
        }
    }
    if roots.len() != 1 {
        return Err("No unique accessible window".into());
    }
    let mut items = vec![];
    let start = std::time::Instant::now();
    while let Some((s, t)) = roots.pop() {
        if items.len() >= 300 || start.elapsed() > Duration::from_secs(6) {
            return Ok(json!({"items":items,"more":true}));
        }
        let p = Proxy::new(&c, s.as_str(), t.as_str(), iface)?;
        let role: String = p.call("GetRoleName", &())?;
        let private = role.contains("password");
        let name = if private {
            String::new()
        } else {
            p.get_property::<String>("Name")?
        };
        let state: Vec<u32> = p.call("GetState", &())?;
        let rect = Proxy::new(&c, s.as_str(), t.as_str(), "org.a11y.atspi.Component")?
            .call::<_, _, (i32, i32, i32, i32)>("GetExtents", &(1u32,))
            .ok();
        items.push(json!({"role":role,"name":name,"checked":state.first().is_some_and(|x|x&16!=0),"rect":rect}));
        if !private {
            roots.extend(children(&p)?.into_iter().filter(|n| n.0 == s).rev())
        }
    }
    Ok(json!({"items":items,"more":false}))
}
