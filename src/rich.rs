use crate::paint;
use gtk::prelude::*;
use gtk::{gdk, glib};

mod imp {
    use super::*;
    use gtk::graphene;
    use gtk::subclass::prelude::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub struct InlineIcon {
        pub tortoise: Cell<bool>,
        pub size: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for InlineIcon {
        const NAME: &'static str = "IslandsInlineIcon";
        type Type = super::InlineIcon;
        type Interfaces = (gdk::Paintable,);
    }

    impl ObjectImpl for InlineIcon {}

    impl PaintableImpl for InlineIcon {
        fn intrinsic_width(&self) -> i32 {
            self.size.get()
        }

        fn intrinsic_height(&self) -> i32 {
            self.size.get()
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            let Some(snapshot) = snapshot.downcast_ref::<gtk::Snapshot>() else {
                return;
            };
            let rect = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
            let cr = snapshot.append_cairo(&rect);
            let side = width.min(height);
            if self.tortoise.get() {
                cr.translate(width / 2.0, height * 0.92);
                cr.scale(side * 1.3, side * 1.3);
                paint::tortoise(&cr, 0.0, -0.18);
            } else {
                cr.translate(width / 2.0, height / 2.0);
                cr.scale(side * 1.9, side * 1.9);
                paint::twigs(&cr, 0);
            }
        }
    }
}

glib::wrapper! {
    pub struct InlineIcon(ObjectSubclass<imp::InlineIcon>) @implements gdk::Paintable;
}

pub fn image(tortoise: bool, px: i32) -> gtk::Image {
    let icon: InlineIcon = glib::Object::new();
    let imp = gtk::subclass::prelude::ObjectSubclassIsExt::imp(&icon);
    imp.tortoise.set(tortoise);
    imp.size.set(px);
    let image = gtk::Image::from_paintable(Some(&icon));
    image.set_pixel_size(px);
    image.set_accessible_role(gtk::AccessibleRole::Presentation);
    image
}
