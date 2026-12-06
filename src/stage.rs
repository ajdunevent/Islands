use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

const MARGIN: i32 = 12;
const MAX_BOARD: i32 = 640;
const MIN_BOARD: i32 = 180;

mod imp {
    use super::*;

    pub struct Stage {
        pub ratio: std::cell::Cell<f64>,
    }

    impl Default for Stage {
        fn default() -> Self {
            Self {
                ratio: std::cell::Cell::new(1.0),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Stage {
        const NAME: &'static str = "IslandsStage";
        type Type = super::Stage;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Stage {
        fn dispose(&self) {
            while let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Stage {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let [top, _, bottom] = self.obj().parts();
            if orientation == gtk::Orientation::Horizontal {
                let w = top
                    .measure(orientation, -1)
                    .0
                    .max(bottom.measure(orientation, -1).0)
                    .max(MIN_BOARD + 2 * MARGIN);
                return (w, w, -1, -1);
            }
            let fixed = top.measure(orientation, -1).1 + bottom.measure(orientation, -1).1;
            let min = fixed + MIN_BOARD + 2 * MARGIN;
            (min, fixed + MAX_BOARD + 2 * MARGIN, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let [top, board, bottom] = self.obj().parts();
            let ht = top.measure(gtk::Orientation::Vertical, width).1;
            let hb = bottom.measure(gtk::Orientation::Vertical, width).1;
            let ratio = self.ratio.get();
            let bw = f64::from(width - 2 * MARGIN)
                .min(f64::from(height - ht - hb - 2 * MARGIN) * ratio)
                .clamp(0.0, f64::from(MAX_BOARD));
            let (bw, bh) = (bw.round() as i32, (bw / ratio).round() as i32);
            let group = ht + bh + hb;
            let y = MARGIN + (height - 2 * MARGIN - group).max(0) / 2;
            top.size_allocate(&gtk::Allocation::new(0, y, width, ht), -1);
            board.size_allocate(&gtk::Allocation::new((width - bw) / 2, y + ht, bw, bh), -1);
            bottom.size_allocate(&gtk::Allocation::new(0, y + ht + bh, width, hb), -1);
        }
    }
}

glib::wrapper! {
    pub struct Stage(ObjectSubclass<imp::Stage>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Stage {
    pub fn new(
        top: &impl IsA<gtk::Widget>,
        board: &impl IsA<gtk::Widget>,
        bottom: &impl IsA<gtk::Widget>,
    ) -> Self {
        let s: Self = glib::Object::new();
        top.set_parent(&s);
        board.set_parent(&s);
        bottom.set_parent(&s);
        s
    }

    pub fn set_ratio(&self, ratio: f64) {
        self.imp().ratio.set(ratio);
        self.queue_resize();
    }

    fn parts(&self) -> [gtk::Widget; 3] {
        let a = self.first_child().unwrap();
        let b = a.next_sibling().unwrap();
        let c = b.next_sibling().unwrap();
        [a, b, c]
    }
}
