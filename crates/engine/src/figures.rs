//! Figures with bones on the graphics card. Each one has its own shape, which is worked out again
//! only when its pose changes. To everything else it is a mesh like any other.

use crate::assets::Model;
use crate::mesh::Vertex;
use crate::rig::{Figure, Share};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

const EACH: u64 = size_of::<Vertex>() as u64;
/// Uniforms have to begin at such places.
const STRIDE: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Data {
    rest: u32,
    now: u32,
    count: u32,
    shares: u32,
    joints: u32,
    /// So that the size starts where the card expects it.
    spare: [u32; 3],
    size: Vec4,
}

/// A model that can move.
struct Kind {
    mesh: usize,
    rest: u32,
    count: u32,
    shares: u32,
    size: Vec3,
    joints: usize,
    reach: Vec3,
    /// For each joint the ball around all corners that follow it, in metres.
    balls: Vec<Vec4>,
}

/// The ball around the corners of every joint.
fn balls(m: &Model, shares: &[Share], joints: usize) -> Vec<Vec4> {
    let mut boxes = vec![(Vec3::INFINITY, Vec3::NEG_INFINITY); joints];
    let corners = || m.mesh.vertices.iter().zip(shares).flat_map(|(v, s)| s.joints.iter().zip(s.parts).filter(|(_, p)| *p > 0).map(|(j, _)| (*j as usize, Vec3::from(v.pos) * m.size)));
    for (j, p) in corners() {
        boxes[j] = (boxes[j].0.min(p), boxes[j].1.max(p));
    }
    let mut balls: Vec<Vec4> = boxes.iter().map(|(a, b)| if a.x <= b.x { ((a + b) * 0.5).extend(0.0) } else { Vec4::splat(-1.0) }).collect();
    for (j, p) in corners() {
        balls[j].w = balls[j].w.max(p.distance(balls[j].truncate()));
    }
    balls
}
/// How far a shape in this pose gets from its middle, in parts of its size. No corner can be outside of all the balls that it follows.
fn reach(balls: &[Vec4], pose: &Figure, size: Vec3) -> Vec3 {
    let mut far = Vec4::ZERO;
    for (b, [x, y, z]) in balls.iter().zip(pose).filter(|(b, _)| b.w >= 0.0) {
        // All three directions at once.
        let m = Mat4::from_cols(*x, *y, *z, Vec4::ZERO).transpose();
        let at = m.x_axis * b.x + m.y_axis * b.y + m.z_axis * b.z + m.w_axis;
        let wide = m.x_axis * m.x_axis + m.y_axis * m.y_axis + m.z_axis * m.z_axis;
        far = far.max(at.abs() + Vec4::from(wide.to_array().map(f32::sqrt)) * b.w);
    }
    // A little more, for lines of ink around it.
    far.truncate() * 1.02 / size
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// It stood still, and what is on the card is right.
    Still,
    /// It moved in the last picture, so where it was has to catch up.
    Settle,
    Moved,
    /// It wasn't there before.
    Fresh,
}

struct Slot {
    kind: usize,
    now: u32,
    joints: u32,
    pose: Figure,
    /// What it was in the last picture.
    drawn: Figure,
    state: State,
    /// It has moved since it was last bent, because nobody saw it.
    late: bool,
    /// How far it gets from its middle as it is now. A smaller place for it means fewer shadows to draw again.
    reach: Vec3,
}

pub struct Figures {
    kinds: Vec<Kind>,
    slots: Vec<Slot>,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    shares: wgpu::Buffer,
    joints: wgpu::Buffer,
    data: wgpu::Buffer,
    /// Where the list of each kind starts.
    firsts: wgpu::Buffer,
    group: Option<wgpu::BindGroup>,
    /// Corners of everything that stands still. The figures come after them.
    still: u32,
    /// Corners of all figures together. As many again hold where they were.
    room: u32,
    /// How many corners fit into one buffer on this card.
    most: u64,
    /// Whether the shapes of the last picture are kept too.
    keep: bool,
}

impl Figures {
    /// `bases` are the first corners of the models, which are numbered from `first` on.
    pub fn new(device: &wgpu::Device, models: &[&Model], bases: &[u32], first: usize, still: u32) -> Option<Self> {
        let (mut kinds, mut shares) = (vec![], vec![]);
        for (i, m) in models.iter().enumerate() {
            let Some(r) = m.rig.as_ref().filter(|_| m.drawing.is_none()) else { continue };
            kinds.push(Kind {
                mesh: first + i, rest: bases[i], count: m.mesh.vertices.len() as u32, shares: shares.len() as u32, size: m.size,
                joints: r.joint_count(), reach: r.reach, balls: balls(m, &r.shares, r.joint_count()),
            });
            shares.extend_from_slice(&r.shares);
        }
        if kinds.is_empty() {
            return None;
        }
        let entry = |binding, ty, has_dynamic_offset| wgpu::BindGroupLayoutEntry {
            binding, visibility: wgpu::ShaderStages::COMPUTE, count: None,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset, min_binding_size: None },
        };
        let list = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("figures"),
            entries: &[entry(0, wgpu::BufferBindingType::Uniform, true), entry(1, list(false), false), entry(2, list(true), false), entry(3, list(true), false), entry(4, list(true), false)],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("pose"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/pose.wgsl").into()) });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("pose"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 })),
            module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None,
        });
        let shares = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("shares"), contents: bytemuck::cast_slice(&shares), usage: wgpu::BufferUsages::STORAGE,
        });
        let empty = Self::buffer(device, 16, wgpu::BufferUsages::STORAGE);
        let l = device.limits();
        let most = l.max_buffer_size.min(l.max_storage_buffer_binding_size as u64).min(u32::MAX as u64) / EACH;
        Some(Self { most, keep: false, kinds, slots: vec![], pipeline, layout, shares, data: empty.clone(), firsts: empty.clone(), joints: empty, group: None, still, room: 0 })
    }

    fn buffer(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("figures"), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    /// Bytes from a figure to where it was in the last picture.
    pub fn before(&self) -> u64 {
        self.room as u64 * EACH
    }
    /// The mesh, first corner and reach of every figure, in the order of their numbers.
    pub fn meshes(&self) -> impl Iterator<Item = (usize, u32, Vec3)> {
        self.slots.iter().map(|s| (self.kinds[s.kind].mesh, s.now, s.reach))
    }

    /// Find a place for each of these. The figures of one model always get the same places, in the same order.
    /// Those that don't fit on the card get none. The second value tells that there were too few, so everything has moved.
    pub fn assign(&mut self, wanted: &[usize]) -> (Vec<Option<usize>>, bool) {
        let kinds: Vec<Option<usize>> = wanted.iter().map(|m| self.kinds.iter().position(|k| k.mesh == *m)).collect();
        let mut grown = false;
        // Where not everybody fits, a crowd does without before the few who stand out.
        let mut order: Vec<usize> = (0..self.kinds.len()).collect();
        order.sort_by_cached_key(|k| kinds.iter().filter(|w| **w == Some(*k)).count() * self.kinds[*k].count as usize);
        for k in order {
            let need = kinds.iter().filter(|w| **w == Some(k)).count();
            let have = self.slots.iter().filter(|s| s.kind == k).count();
            // A few more than needed, so that a growing crowd doesn't do this each time.
            let goal = if need > have { need + need / 4 } else { have };
            for _ in have..goal {
                if self.still as u64 + (self.room + self.kinds[k].count) as u64 * 2 > self.most {
                    break;
                }
                self.room += self.kinds[k].count;
                self.slots.push(Slot { kind: k, now: 0, joints: 0, pose: vec![], drawn: vec![], state: State::Still, late: false, reach: self.kinds[k].reach });
                grown = true;
            }
        }
        if grown {
            let (mut corner, mut joint) = (0, 0);
            for s in &mut self.slots {
                let k = &self.kinds[s.kind];
                (s.now, s.joints) = (self.still + corner, joint);
                (s.pose, s.drawn, s.state) = (vec![], vec![], State::Still);
                corner += k.count;
                // The pose, and the one before.
                joint += k.joints as u32 * 2;
            }
        }
        let mut free: Vec<Vec<usize>> = vec![vec![]; self.kinds.len()];
        for (i, s) in self.slots.iter().enumerate().rev() {
            free[s.kind].push(i);
        }
        let found = kinds.iter().map(|k| free[(*k)?].pop()).collect();
        (found, grown)
    }

    /// A larger buffer for all corners, with those that stand still already in it.
    pub fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, corners: &mut wgpu::Buffer) {
        let bigger = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vertices"), size: (self.still + self.room * 2) as u64 * EACH, usage: corners.usage(), mapped_at_creation: false,
        });
        // The parts and pictures of each corner never change, so they are copied once.
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(corners, 0, &bigger, 0, self.still as u64 * EACH);
        for s in &self.slots {
            let k = &self.kinds[s.kind];
            for to in [s.now, s.now + self.room] {
                encoder.copy_buffer_to_buffer(corners, k.rest as u64 * EACH, &bigger, to as u64 * EACH, k.count as u64 * EACH);
            }
        }
        queue.submit([encoder.finish()]);
        *corners = bigger;
        let joints: usize = self.slots.iter().map(|s| self.kinds[s.kind].joints).sum();
        self.joints = Self::buffer(device, joints.max(1) as u64 * 2 * 48, wgpu::BufferUsages::STORAGE);
        self.data = Self::buffer(device, (self.slots.len() * 2 * size_of::<Data>()) as u64, wgpu::BufferUsages::STORAGE);
        self.firsts = Self::buffer(device, self.kinds.len() as u64 * STRIDE, wgpu::BufferUsages::UNIFORM);
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("figures"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.firsts, offset: 0, size: wgpu::BufferSize::new(16) }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: corners.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.shares.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: self.joints.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: self.data.as_entire_binding() },
            ],
        }));
    }

    /// Take a new pose. Returns whether it differs from the one before.
    pub fn pose(&mut self, slot: usize, pose: &Figure, fresh: bool) -> bool {
        let s = &mut self.slots[slot];
        if s.pose.len() != self.kinds[s.kind].joints.min(pose.len()) {
            s.state = State::Fresh;
        } else if s.pose == *pose {
            if fresh && s.state != State::Still {
                s.state = State::Fresh;
            }
            return false;
        } else if fresh {
            s.state = State::Fresh;
        } else if s.state != State::Fresh {
            s.state = State::Moved;
        }
        s.pose.clone_from(pose);
        let k = &self.kinds[s.kind];
        let far = reach(&k.balls, pose, k.size);
        s.reach = if far.is_finite() { far } else { k.reach };
        true
    }

    pub fn reach(&self, slot: usize) -> Vec3 {
        self.slots[slot].reach
    }

    /// Work out the shapes that have changed. Returns which these are.
    /// Only those that are `seen` are bent. The others wait until they are.
    /// `keep` asks for the shapes of the last picture too, which moving things are drawn with.
    pub fn draw(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, keep: bool, seen: impl Fn(usize) -> bool) -> Vec<usize> {
        if keep && !self.keep {
            for s in self.slots.iter_mut().filter(|s| !s.pose.is_empty()) {
                s.state = State::Fresh;
            }
        }
        self.keep = keep;
        for (i, s) in self.slots.iter_mut().enumerate().filter(|(_, s)| s.state != State::Still) {
            let seen = seen(i);
            if seen && s.late {
                // Where it was in the last picture is not where it was last bent.
                s.state = State::Fresh;
            }
            s.late = !seen;
        }
        let Some(group) = self.group.as_ref().filter(|_| self.slots.iter().any(|s| s.state != State::Still && !s.late)) else { return vec![] };
        let mut changed = vec![];
        // One step for each kind. The card finishes one step before it starts the next, so a step for each figure would be slow.
        let mut lists: Vec<Vec<Data>> = vec![vec![]; self.kinds.len()];
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("figures"), timestamp_writes: None });
        pass.set_pipeline(&self.pipeline);
        for (i, s) in self.slots.iter_mut().enumerate().filter(|(_, s)| s.state != State::Still && !s.late) {
            let k = &self.kinds[s.kind];
            if s.state != State::Settle {
                changed.push(i);
            } else if !keep {
                s.state = State::Still;
                continue;
            }
            if s.state != State::Moved {
                s.drawn.clone_from(&s.pose);
            }
            queue.write_buffer(&self.joints, s.joints as u64 * 48, bytemuck::cast_slice(&s.pose));
            if keep {
                queue.write_buffer(&self.joints, (s.joints as usize + k.joints) as u64 * 48, bytemuck::cast_slice(&s.drawn));
            }
            s.drawn.clone_from(&s.pose);
            let data = Data {
                rest: k.rest, now: s.now, count: k.count, shares: k.shares, joints: s.joints,
                spare: [0; 3], size: k.size.extend(0.0),
            };
            lists[s.kind].push(data);
            if keep {
                // Where it was is worked out like another figure. Copying it from there takes several times as long.
                lists[s.kind].push(Data { now: s.now + self.room, joints: s.joints + k.joints as u32, ..data });
            }
            s.state = if s.state == State::Settle || s.state == State::Fresh { State::Still } else { State::Settle };
        }
        let mut first = 0;
        for (i, list) in lists.iter().enumerate().filter(|l| !l.1.is_empty()) {
            let at = i as u64 * STRIDE;
            queue.write_buffer(&self.firsts, at, bytemuck::cast_slice(&[first as u32, 0, 0, 0]));
            queue.write_buffer(&self.data, (first * size_of::<Data>()) as u64, bytemuck::cast_slice(list));
            pass.set_bind_group(0, group, &[at as u32]);
            pass.dispatch_workgroups(self.kinds[i].count.div_ceil(64), list.len() as u32, 1);
            first += list.len();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Mesh;
    use crate::rig::{Rig, tests::pole};
    use std::sync::Arc;

    fn read(device: &wgpu::Device, queue: &wgpu::Queue, from: &wgpu::Buffer) -> Vec<Vertex> {
        let to = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: from.size(), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = device.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(from, 0, &to, 0, from.size());
        queue.submit([e.finish()]);
        to.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        bytemuck::pod_collect_to_vec(&to.slice(..).get_mapped_range().unwrap())
    }

    /// Whatever somebody does, all of them is inside the room that is kept for them, and that is smaller than room for everything they can do.
    #[test]
    fn nobody_gets_out_of_their_room() {
        let m = crate::character::Character::read("{}").unwrap().make().unwrap();
        let rig = m.rig.as_ref().unwrap();
        let all = balls(&m, &rig.shares, rig.joint_count());
        let step = m.mesh.vertices.len() / 3000 + 1;
        let (mut sum, mut n) = (0.0, 0.0);
        for name in rig.names() {
            let mut motion = crate::rig::Motion::default();
            motion.play(rig, name, 1.0, true).unwrap();
            for _ in 0..3 {
                for _ in 0..30 {
                    motion.step(rig, None, crate::rig::Going { scale: 1.0, ..Default::default() });
                }
                let pose = rig.figure(&motion.pose(rig, 1.0));
                let room = reach(&all, &pose, m.size);
                for i in (0..m.mesh.vertices.len()).step_by(step) {
                    let p = rig.moved(&pose, i, Vec3::from(m.mesh.vertices[i].pos) * m.size) / m.size;
                    assert!(p.abs().cmple(room + 1e-4).all(), "{name}: {p} is outside of {room}");
                }
                sum += (room * m.size).length() / (rig.reach * m.size).length();
                n += 1.0;
            }
        }
        let (pose, began) = (rig.figure(&rig.rest), std::time::Instant::now());
        for _ in 0..1000 {
            std::hint::black_box(reach(&all, std::hint::black_box(&pose), m.size));
        }
        println!("{:.2} µs for a pose", began.elapsed().as_secs_f32() * 1000.0);
        println!("{:.2} of the room for everything", sum / n);
        assert!(sum / n < 0.8);
    }

    /// Runs on the processor, with the graphics card that Windows pretends to have.
    #[test]
    fn the_card_bends_shapes_as_planned() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let ask = wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() };
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&ask)) else { return };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();

        let size = Vec3::new(0.5, 2.0, 1.0);
        let shares = vec![Share::new(vec![(0, 1.0)]), Share::new(vec![(1, 1.0)]), Share::new(vec![(0, 0.25), (1, 0.75)])];
        let mut mesh = Mesh::default();
        let normal = Vec3::new(0.6, 0.0, 0.8);
        for p in [Vec3::new(0.5, -0.5, 0.0), Vec3::new(-0.5, 0.5, 0.2), Vec3::new(0.1, 0.0, -0.5)] {
            mesh.vertices.push(Vertex { pos: p.to_array(), normal: (normal * size).normalize().to_array(), tangent: [1.0, 0.0, 0.0], uv: [0.3, 0.7], part: 7 });
        }
        let rig = Rig::new(pole(), Mat4::from_translation(-Vec3::Y), shares);
        let bent = rig.clips[0].places[rig.clips[0].places.len() - 2..].to_vec();
        let model = Model { mesh, size, parts: vec![], surfaces: vec![], centre: Vec3::ZERO, lamps: vec![], rig: Some(Arc::new(rig)), drawing: None };
        let rig = model.rig.as_ref().unwrap();

        // One corner of something else comes first.
        let other = Vertex { pos: [9.0; 3], normal: [0.0; 3], tangent: [0.0; 3], uv: [0.0; 2], part: 1 };
        let all: Vec<Vertex> = [other].into_iter().chain(model.mesh.vertices.iter().copied()).collect();
        let mut corners = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None, contents: bytemuck::cast_slice(&all),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        });
        let mut f = Figures::new(&device, &[&model], &[1], 5, 4).unwrap();
        assert_eq!(f.assign(&[5]), (vec![Some(0)], true));
        assert_eq!(f.assign(&[5, 5, 2]), (vec![Some(0), Some(1), None], true));
        f.grow(&device, &queue, &mut corners);
        assert_eq!(f.assign(&[5, 5]), (vec![Some(0), Some(1)], false));
        // A full card shows the others at rest, and doesn't try again each time.
        let most = std::mem::replace(&mut f.most, 4 + 2 * 3 * 2);
        assert_eq!(f.assign(&[5, 5, 5]), (vec![Some(0), Some(1), None], false));
        f.most = most;
        let draw = |f: &mut Figures| {
            let mut e = device.create_command_encoder(&Default::default());
            let changed = f.draw(&queue, &mut e, true, |_| true);
            queue.submit([e.finish()]);
            (changed, read(&device, &queue, &corners))
        };
        let (rest, bow) = (rig.figure(&rig.rest), rig.figure(&bent));
        let check = |v: &[Vertex], pose: &Figure, what: &str| {
            for i in 0..3 {
                let expected = rig.moved(pose, i, Vec3::from(model.mesh.vertices[i].pos) * size) / size;
                assert!(expected.distance(v[i].pos.into()) < 1e-3, "{what}, corner {i}: {expected} is {:?}", v[i].pos);
            }
        };
        f.pose(0, &rest, true);
        f.pose(1, &bow, true);
        let (changed, v) = draw(&mut f);
        assert_eq!(changed, [0, 1]);
        // Two figures, and then where both were.
        check(&v[4..], &rest, "resting");
        check(&v[7..], &bow, "bent");
        check(&v[10..], &rest, "resting before");
        check(&v[13..], &bow, "bent before");
        assert_eq!((v[8].uv, v[8].part, v[0].pos), ([0.3, 0.7], 7, [9.0; 3]));
        let turned = glam::Quat::from_rotation_z(1.0) * normal;
        assert!((Vec3::from(v[8].normal) / size).normalize().distance(turned) < 1e-3, "{:?}", v[8].normal);
        assert_eq!(draw(&mut f).0, [0usize; 0], "nothing moved");

        // It bends, and one picture later the old shape has caught up.
        assert!(f.pose(0, &bow, false) && !f.pose(1, &bow, false));
        let (changed, v) = draw(&mut f);
        assert_eq!(changed, [0]);
        check(&v[4..], &bow, "now bent");
        check(&v[10..], &rest, "was resting");
        assert!(!f.pose(0, &bow, false));
        let (changed, v) = draw(&mut f);
        assert!(changed.is_empty());
        check(&v[4..], &bow, "still bent");
        check(&v[10..], &bow, "caught up");
    }
}
