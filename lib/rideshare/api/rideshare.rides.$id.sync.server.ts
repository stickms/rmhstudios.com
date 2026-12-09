import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/rideshare/rideshare.contract';
import { prisma } from '@/lib/prisma.server';
import { refuse, rideChatClosed } from '@/lib/rideshare/safety.server';

/**
 * Lightweight snapshot of a single ride for the live trip panel: status, the
 * other party, the driver's recent location, and chat messages. Polled every
 * few seconds by both rider and driver. Only the rider/driver may read it.
 */
export const route = apiRoute('/api/rideshare/rides/$id/sync', {
  GET: implement(C.syncRideApi, {}, async ({ params, session }) => {
    const userId = session.user.id;

    const ride = await prisma.ride.findUnique({
      where: { id: params.id },
      select: {
        id: true,
        status: true,
        rideClass: true,
        pickupLabel: true,
        pickupLat: true,
        pickupLng: true,
        dropoffLabel: true,
        dropoffLat: true,
        dropoffLng: true,
        distanceMeters: true,
        durationSeconds: true,
        estimatedFareCents: true,
        tipCents: true,
        requestedAt: true,
        acceptedAt: true,
        completedAt: true,
        cancelledAt: true,
        ratingByRider: true,
        ratingByDriver: true,
        riderId: true,
        driverId: true,
        rider: { select: { id: true, name: true, handle: true, image: true } },
        driver: {
          select: {
            id: true,
            name: true,
            handle: true,
            image: true,
            rideshareDriver: {
              select: {
                vehicleMake: true,
                vehicleModel: true,
                vehicleColor: true,
                vehicleYear: true,
                licensePlate: true,
                seats: true,
                lastLat: true,
                lastLng: true,
                locationUpdatedAt: true,
                ratingCount: true,
                ratingTotal: true,
              },
            },
          },
        },
        messages: {
          orderBy: { createdAt: 'asc' },
          take: 100,
          select: { id: true, senderId: true, content: true, createdAt: true },
        },
      },
    });

    if (!ride) {
      return refuse('NOT_FOUND');
    }
    const isRider = ride.riderId === userId;
    const isDriver = ride.driverId === userId;
    if (!isRider && !isDriver) {
      return refuse('FORBIDDEN');
    }

    const chatClosed = await rideChatClosed(ride, userId);
    const { riderId, driverId, ...rest } = ride;
    void riderId;
    void driverId;
    const vehicle = rest.driver?.rideshareDriver ?? null;
    // The driver's position is one row per driver, overwritten on every later trip. Only this trip's rider sees it,
    // only while the trip is under way and neither party has blocked the other (exactly when chat is open), and only
    // a point written after this trip was accepted, so a finished or cancelled ride never tracks the driver.
    const showDriverLocation =
      isRider &&
      !chatClosed &&
      !!vehicle?.locationUpdatedAt &&
      !!ride.acceptedAt &&
      vehicle.locationUpdatedAt.getTime() >= ride.acceptedAt.getTime();
    const driver =
      rest.driver && vehicle && !showDriverLocation
        ? {
            ...rest.driver,
            rideshareDriver: { ...vehicle, lastLat: null, lastLng: null, locationUpdatedAt: null },
          }
        : rest.driver;
    return Response.json({
      ride: { ...rest, driver, chatClosed },
      role: isRider ? 'rider' : 'driver',
    });
  }),
});
