//! A row of children that wraps onto the next line when it is full, each
//! child at its own width (GtkFlowBox lines its children up in columns).
//! libadwaita has `WrapBox` from 1.7 on; this keeps the app on 1.5.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

const GAP: i32 = 8;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Wrap;

    #[glib::object_subclass]
    impl ObjectSubclass for Wrap {
        const NAME: &'static str = "DingenWrap";
        type Type = super::Wrap;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Wrap {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Wrap {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let children = self.obj().visible_children();
            if orientation == gtk::Orientation::Horizontal {
                // At least the widest child; at most all of them on one line.
                let widest = children
                    .iter()
                    .map(|c| c.measure(orientation, -1).0)
                    .max()
                    .unwrap_or(0);
                let all: i32 = children.iter().map(|c| c.measure(orientation, -1).1).sum::<i32>()
                    + GAP * (children.len() as i32 - 1).max(0);
                return (widest, all.max(widest), -1, -1);
            }
            let height = lines(&children, if for_size < 0 { i32::MAX } else { for_size })
                .iter()
                .map(|line| line.height)
                .sum::<i32>()
                + GAP
                    * (lines(&children, if for_size < 0 { i32::MAX } else { for_size }).len() as i32 - 1)
                        .max(0);
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let children = self.obj().visible_children();
            let mut y = 0;
            for line in lines(&children, width) {
                let mut x = 0;
                for (child, w) in line.children {
                    let h = child.measure(gtk::Orientation::Vertical, w).1;
                    let top = y + (line.height - h) / 2;
                    child.size_allocate(&gtk::Allocation::new(x, top, w, h), -1);
                    x += w + GAP;
                }
                y += line.height + GAP;
            }
        }
    }

    struct Line {
        children: Vec<(gtk::Widget, i32)>,
        height: i32,
    }

    /// The children per line at a width, each at its natural width (or the
    /// whole width, when it is wider).
    fn lines(children: &[gtk::Widget], width: i32) -> Vec<Line> {
        let mut out: Vec<Line> = vec![];
        let mut used = 0;
        for child in children {
            let w = child
                .measure(gtk::Orientation::Horizontal, -1)
                .1
                .min(width.max(1));
            let h = child.measure(gtk::Orientation::Vertical, w).1;
            match out.last_mut() {
                Some(line) if used + GAP + w <= width => {
                    line.children.push((child.clone(), w));
                    line.height = line.height.max(h);
                    used += GAP + w;
                }
                _ => {
                    out.push(Line {
                        children: vec![(child.clone(), w)],
                        height: h,
                    });
                    used = w;
                }
            }
        }
        out
    }

    impl super::Wrap {
        fn visible_children(&self) -> Vec<gtk::Widget> {
            let mut out = vec![];
            let mut child = self.first_child();
            while let Some(c) = child {
                if c.is_visible() {
                    out.push(c.clone());
                }
                child = c.next_sibling();
            }
            out
        }
    }
}

glib::wrapper! {
    pub struct Wrap(ObjectSubclass<imp::Wrap>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Wrap {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl Wrap {
    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
    }

    pub fn remove_all(&self) {
        while let Some(child) = self.first_child() {
            child.unparent();
        }
    }
}
