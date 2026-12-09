import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/rideshare/rideshare.contract';
import { rateRideBody } from '@/lib/rideshare/rideshare-schema';
import { prisma } from '@/lib/prisma.server';
import { refuse } from '@/lib/rideshare/safety.server';

export const route = apiRoute('/api/rideshare/rides/$id/rate', {
  POST: implement(
    C.rateRideApi,
    {
      body: rateRideBody,
      rateLimit: 'write',
      invalid: () => refuse('INVALID_INPUT'),
    },
    async ({ params, session, body }) => {
      const userId = session.user.id;

      const rating = body.rating;

      const ride = await prisma.ride.findUnique({
        where: { id: params.id },
        select: {
          id: true,
          riderId: true,
          driverId: true,
          status: true,
          ratingByRider: true,
          ratingByDriver: true,
        },
      });
      if (!ride) {
        return refuse('NOT_FOUND');
      }
      if (ride.status !== 'COMPLETED') {
        return refuse('RIDE_NOT_READY');
      }
      const isRider = ride.riderId === userId;
      const isDriver = ride.driverId === userId;
      if (!isRider && !isDriver) {
        return refuse('FORBIDDEN');
      }

      if (isRider) {
        if (ride.ratingByRider != null) {
          return refuse('CONFLICT');
        }
        // Record the rider's rating and roll it into the driver's aggregate. Compare-and-set on the unrated ride, so
        // parallel requests that all passed the check above add one rating to the aggregate, not one each.
        const driverId = ride.driverId;
        const applied = await prisma.$transaction(async (tx) => {
          const r = await tx.ride.updateMany({
            where: { id: ride.id, riderId: userId, status: 'COMPLETED', ratingByRider: null },
            data: { ratingByRider: rating },
          });
          if (r.count !== 1) return false;
          if (driverId) {
            await tx.rideshareDriver.update({
              where: { userId: driverId },
              data: { ratingCount: { increment: 1 }, ratingTotal: { increment: rating } },
            });
          }
          return true;
        });
        if (!applied) {
          return refuse('CONFLICT');
        }
      } else {
        if (ride.ratingByDriver != null) {
          return refuse('CONFLICT');
        }
        const r = await prisma.ride.updateMany({
          where: { id: ride.id, driverId: userId, status: 'COMPLETED', ratingByDriver: null },
          data: { ratingByDriver: rating },
        });
        if (r.count !== 1) {
          return refuse('CONFLICT');
        }
      }

      return Response.json({ ok: true });
    },
  ),
});
